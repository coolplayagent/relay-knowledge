mod java_chains;

use rusqlite::{Connection, params_from_iter, types::Value};

use crate::{
    domain::{
        CodeQueryKind, CodeRepositoryStatus, CodeRetrievalHit, CodeRetrievalLayer,
        CodeRetrievalRequest, RepositoryCodeRange,
    },
    storage::StorageError,
};

use super::super::{
    HitParts, escape_sql_like, filter_dedupe_sort_truncate, hit_from_parts,
    prepare_code_search_statement,
    relevance::{
        path_filter_sql_for_column, push_path_filter_values, push_query_path_substring_filter_sql,
        push_query_path_substring_filter_values,
    },
    required_scope,
    rows::CallRow,
    scoring::path_ranking::{path_looks_like_test_or_benchmark, query_mentions_test_or_benchmark},
    selected_row,
};

struct AmbiguousCalleeContext {
    java_return: Option<java_chains::FactoryReturn>,
    callee_name: String,
    path: String,
    language_id: String,
    line_range: RepositoryCodeRange,
    target_hint: Option<String>,
    caller_name: Option<String>,
    caller_signature: Option<String>,
    caller_excerpt: Option<String>,
    caller_canonical_symbol_id: Option<String>,
}

struct CalleeImplementationCandidate {
    java_owner_header: Option<String>,
    java_owner_id: Option<String>,
    file_id: String,
    path: String,
    language_id: String,
    symbol_snapshot_id: String,
    canonical_symbol_id: String,
    name: String,
    signature: String,
    byte_range: RepositoryCodeRange,
    line_range: RepositoryCodeRange,
    body_excerpt: Option<String>,
    parse_status: String,
    degraded_reason: Option<String>,
    is_generated: bool,
}

const AMBIGUOUS_CALLEE_IMPLEMENTATION_LIMIT: usize = 120;
const AMBIGUOUS_CALLEE_CONTEXT_LIMIT: usize = 32;
const AMBIGUOUS_CALLEE_CONTEXT_MIN_SCORE: f64 = 1.5;
const AMBIGUOUS_CALLEE_IMPLEMENTATION_BASE_SCORE: f64 = 1.65;
const AMBIGUOUS_CALLEE_IMPLEMENTATION_MAX_SCORE: f64 = 5.25;
const AMBIGUOUS_CALLEE_TARGET_HINT_TERM_LIMIT: usize = 8;

pub(super) fn search_ambiguous_callee_implementation_hits(
    connection: &Connection,
    status: &CodeRepositoryStatus,
    request: &CodeRetrievalRequest,
    rows: &[CallRow],
) -> Result<Vec<CodeRetrievalHit>, StorageError> {
    if request.code_query_kind != CodeQueryKind::Callees {
        return Ok(Vec::new());
    }
    let mut contexts = ambiguous_callee_contexts(rows);
    if !request.query_path_substrings.is_empty() {
        contexts.retain(|context| {
            context.java_return.is_none()
                || super::super::hits::path_substrings_allow_hit(
                    &context.path,
                    &request.query_path_substrings,
                )
        });
    }
    java_chains::check_owners(connection, status, &mut contexts)?;
    if contexts.is_empty() {
        return Ok(Vec::new());
    }

    let candidates = search_callee_implementation_candidates(
        connection,
        status,
        &contexts,
        request,
        AMBIGUOUS_CALLEE_IMPLEMENTATION_LIMIT,
    )?;
    let query_has_test_intent = query_mentions_test_or_benchmark(&request.query);
    let candidates = candidates
        .into_iter()
        .filter(|candidate| {
            selected_row(
                &candidate.path,
                &candidate.language_id,
                candidate.is_generated,
                status,
                request,
            ) && (query_has_test_intent || !path_looks_like_test_or_benchmark(&candidate.path))
        })
        .collect::<Vec<_>>();
    contexts.retain(|context| java_chains::visible_contract(context, &candidates));
    let mut hits = candidates
        .into_iter()
        .filter_map(|candidate| {
            let (context, context_score) = best_ambiguous_callee_context(&candidate, &contexts)?;
            let caller = context.caller_name.as_deref().unwrap_or("<module>");
            let score = ambiguous_callee_implementation_score(
                &candidate,
                query_has_test_intent,
                context_score,
            );
            (score > 0.0).then(|| {
                let edge_target_hint = context
                    .target_hint
                    .clone()
                    .filter(|target_hint| !target_hint.trim().is_empty())
                    .unwrap_or_else(|| candidate.name.clone());
                let excerpt = ambiguous_callee_implementation_excerpt(
                    caller,
                    &candidate.name,
                    &candidate.signature,
                    candidate.body_excerpt.as_deref(),
                    context
                        .java_return
                        .as_ref()
                        .map(|_| edge_target_hint.as_str()),
                );
                hit_from_parts(
                    status,
                    HitParts {
                        path: candidate.path,
                        language_id: candidate.language_id,
                        byte_range: candidate.byte_range,
                        line_range: candidate.line_range,
                        symbol_snapshot_id: Some(candidate.symbol_snapshot_id),
                        canonical_symbol_id: Some(candidate.canonical_symbol_id),
                        file_id: Some(candidate.file_id),
                        retrieval_layers: vec![
                            CodeRetrievalLayer::CallGraph,
                            CodeRetrievalLayer::Definition,
                        ],
                        score,
                        excerpt,
                        is_generated: candidate.is_generated,
                        degraded_reason: candidate.degraded_reason,
                        edge_kind: Some("call".to_owned()),
                        edge_resolution_state: Some("inferred".to_owned()),
                        edge_target_hint: Some(edge_target_hint),
                        edge_confidence_basis_points: Some(5_500),
                        edge_confidence_tier: Some("inferred".to_owned()),
                    },
                )
            })
        })
        .collect::<Vec<_>>();
    filter_dedupe_sort_truncate(&mut hits, request);

    Ok(hits)
}

fn ambiguous_callee_contexts(rows: &[CallRow]) -> Vec<AmbiguousCalleeContext> {
    let mut contexts = Vec::new();
    let ambiguous = rows
        .iter()
        .filter(|row| row.resolution_state == "ambiguous" && !row.callee_name.trim().is_empty())
        .map(|row| (row, None));
    for (row, java_return) in ambiguous.chain(java_chains::chained_receivers(rows)) {
        let duplicate = contexts.iter().any(|context: &AmbiguousCalleeContext| {
            context.callee_name == row.callee_name
                && context.java_return == java_return
                && context.path == row.path
                && context.caller_name == row.caller_name
                && context.target_hint == row.target_hint
                && context.line_range.start == row.line_range.start
                && context.line_range.end == row.line_range.end
        });
        if !duplicate {
            contexts.push(AmbiguousCalleeContext {
                java_return,
                callee_name: row.callee_name.clone(),
                path: row.path.clone(),
                language_id: row.language_id.clone(),
                line_range: row.line_range.clone(),
                target_hint: row.target_hint.clone(),
                caller_name: row.caller_name.clone(),
                caller_signature: row.caller_signature.clone(),
                caller_excerpt: row.caller_excerpt.clone(),
                caller_canonical_symbol_id: row.caller_canonical_symbol_id.clone(),
            });
        }
        if contexts.len() >= AMBIGUOUS_CALLEE_CONTEXT_LIMIT {
            break;
        }
    }

    contexts
}

fn search_callee_implementation_candidates(
    connection: &Connection,
    status: &CodeRepositoryStatus,
    contexts: &[AmbiguousCalleeContext],
    request: &CodeRetrievalRequest,
    limit: usize,
) -> Result<Vec<CalleeImplementationCandidate>, StorageError> {
    let callee_names = ambiguous_context_callee_lookup_names(contexts);
    let language_ids = unique_context_values(contexts, |context| context.language_id.as_str());
    let exact_paths = unique_context_values(contexts, |context| context.path.as_str());
    let path_prefixes = ambiguous_context_path_prefixes(contexts);
    let target_hint_term_sets = ambiguous_context_target_hint_term_sets(contexts);
    if callee_names.is_empty() || language_ids.is_empty() {
        return Ok(Vec::new());
    }
    let placeholders = std::iter::repeat_n("?", callee_names.len())
        .collect::<Vec<_>>()
        .join(", ");
    let language_placeholders = std::iter::repeat_n("?", language_ids.len())
        .collect::<Vec<_>>()
        .join(", ");
    let candidate_scope_predicate =
        callee_candidate_scope_predicate(&exact_paths, &path_prefixes, &target_hint_term_sets);
    let target_hint_order_expression =
        callee_candidate_target_hint_order_expression(&target_hint_term_sets);
    let mut path_filter = path_filter_sql_for_column("s.path", status, request);
    let mut path_conditions = Vec::new();
    push_query_path_substring_filter_sql(
        &mut path_conditions,
        "s.path",
        &request.query_path_substrings,
    );
    for condition in path_conditions {
        path_filter.push_str(" AND ");
        path_filter.push_str(&condition);
    }
    let generated_filter = if request.exclude_generated {
        "AND f.is_generated = 0"
    } else {
        ""
    };
    let owner_header = if contexts.iter().any(|context| context.java_return.is_some()) {
        java_chains::OWNER_HEADER
    } else {
        "NULL, NULL"
    };
    let sql = format!(
        "
        SELECT s.file_id, s.path, s.language_id, s.symbol_snapshot_id,
               s.canonical_symbol_id, s.name, s.signature, s.byte_start, s.byte_end,
               s.line_start, s.line_end, f.parse_status, f.degraded_reason,
               f.is_generated,
               (
                   SELECT chunk.content
                   FROM code_repository_chunks chunk
                   WHERE chunk.source_scope = s.source_scope
                     AND chunk.symbol_snapshot_id = s.symbol_snapshot_id
                   ORDER BY (chunk.line_end - chunk.line_start) DESC,
                            chunk.line_start ASC,
                            chunk.chunk_id ASC
                   LIMIT 1
               ) AS body_excerpt, {owner_header}
        FROM code_repository_symbols s
        INNER JOIN code_repository_files f
            ON f.source_scope = s.source_scope AND f.path = s.path
        WHERE s.source_scope = ?
          AND s.name IN ({placeholders})
          AND s.language_id IN ({language_placeholders})
          AND ({candidate_scope_predicate})
          AND s.kind IN ('function', 'method')
          {path_filter}
          {generated_filter}
        ORDER BY f.is_generated ASC, {target_hint_order_expression} ASC, s.path ASC, s.line_start ASC
        LIMIT ?
        "
    );
    let mut values = vec![Value::Text(required_scope(status)?.to_owned())];
    values.extend(callee_names.into_iter().map(Value::Text));
    values.extend(language_ids.into_iter().map(Value::Text));
    values.extend(exact_paths.into_iter().map(Value::Text));
    values.extend(path_prefixes.into_iter().map(Value::Text));
    push_target_hint_term_values(&mut values, &target_hint_term_sets);
    push_path_filter_values(&mut values, &status.path_filters);
    push_path_filter_values(&mut values, &request.repository.path_filters);
    push_query_path_substring_filter_values(&mut values, &request.query_path_substrings);
    push_target_hint_term_values(&mut values, &target_hint_term_sets);
    values.push(Value::Integer(limit as i64));

    let mut statement = prepare_code_search_statement(connection, &sql)?;
    let rows = statement.query_map(params_from_iter(values), |row| {
        Ok(CalleeImplementationCandidate {
            file_id: row.get(0)?,
            path: row.get(1)?,
            language_id: row.get(2)?,
            symbol_snapshot_id: row.get(3)?,
            canonical_symbol_id: row.get(4)?,
            name: row.get(5)?,
            signature: row.get(6)?,
            byte_range: RepositoryCodeRange {
                start: row.get(7)?,
                end: row.get(8)?,
            },
            line_range: RepositoryCodeRange {
                start: row.get(9)?,
                end: row.get(10)?,
            },
            parse_status: row.get(11)?,
            degraded_reason: row.get(12)?,
            is_generated: row.get::<_, i64>(13)? != 0,
            body_excerpt: row.get(14)?,
            java_owner_header: row.get(15)?,
            java_owner_id: row.get(16)?,
        })
    })?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StorageError::from)
}

fn unique_context_values<F>(contexts: &[AmbiguousCalleeContext], value: F) -> Vec<String>
where
    F: Fn(&AmbiguousCalleeContext) -> &str,
{
    let mut values = Vec::new();
    for context in contexts {
        let value = value(context).trim();
        if !value.is_empty() && !values.iter().any(|existing| existing == value) {
            values.push(value.to_owned());
        }
    }

    values
}

fn ambiguous_context_callee_lookup_names(contexts: &[AmbiguousCalleeContext]) -> Vec<String> {
    let mut names = Vec::new();
    for context in contexts {
        let Some(name) = callable_leaf_name(&context.callee_name) else {
            continue;
        };
        if !names.iter().any(|existing| existing == &name) {
            names.push(name);
        }
    }

    names
}

fn ambiguous_context_path_prefixes(contexts: &[AmbiguousCalleeContext]) -> Vec<String> {
    let mut prefixes = Vec::new();
    for context in contexts {
        let Some(parent) = parent_path(&context.path) else {
            continue;
        };
        let prefix = format!("{}/%", escape_sql_like(parent));
        if !prefixes.contains(&prefix) {
            prefixes.push(prefix);
        }
    }

    prefixes
}

fn ambiguous_context_target_hint_term_sets(
    contexts: &[AmbiguousCalleeContext],
) -> Vec<Vec<String>> {
    let mut sets = Vec::new();
    for context in contexts {
        // A factory method name is not a type or namespace hint.
        if context.java_return.is_some() {
            continue;
        }
        let callee_leaf = callable_leaf_name(&context.callee_name).unwrap_or_default();
        let terms = specific_target_hint_terms(context.target_hint.as_deref(), &callee_leaf)
            .into_iter()
            .take(AMBIGUOUS_CALLEE_TARGET_HINT_TERM_LIMIT)
            .collect::<Vec<_>>();
        if !terms.is_empty() && !sets.contains(&terms) {
            sets.push(terms);
        }
    }

    sets
}

fn callee_candidate_scope_predicate(
    exact_paths: &[String],
    path_prefixes: &[String],
    target_hint_term_sets: &[Vec<String>],
) -> String {
    let mut predicates = Vec::new();
    if !exact_paths.is_empty() {
        predicates.push(format!(
            "s.path IN ({})",
            std::iter::repeat_n("?", exact_paths.len())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !path_prefixes.is_empty() {
        predicates.push(format!(
            "({})",
            std::iter::repeat_n("s.path LIKE ? ESCAPE '\\'", path_prefixes.len())
                .collect::<Vec<_>>()
                .join(" OR ")
        ));
    }
    for term_set in target_hint_term_sets {
        predicates.push(callee_candidate_target_hint_match_predicate(term_set));
    }

    if predicates.is_empty() {
        "0 = 1".to_owned()
    } else {
        predicates.join(" OR ")
    }
}

fn callee_candidate_target_hint_order_expression(target_hint_term_sets: &[Vec<String>]) -> String {
    let predicates = target_hint_term_sets
        .iter()
        .map(|term_set| callee_candidate_target_hint_match_predicate(term_set))
        .collect::<Vec<_>>();
    if predicates.is_empty() {
        "1".to_owned()
    } else {
        format!("CASE WHEN ({}) THEN 0 ELSE 1 END", predicates.join(" OR "))
    }
}

fn callee_candidate_target_hint_match_predicate(term_set: &[String]) -> String {
    format!(
        "({})",
        std::iter::repeat_n(
            "lower(coalesce(s.canonical_symbol_id, '') || ' ' || coalesce(s.signature, '') || ' ' || s.path) LIKE ? ESCAPE '\\'",
            term_set.len(),
        )
        .collect::<Vec<_>>()
        .join(" AND ")
    )
}

fn push_target_hint_term_values(values: &mut Vec<Value>, target_hint_term_sets: &[Vec<String>]) {
    for term_set in target_hint_term_sets {
        values.extend(
            term_set
                .iter()
                .map(|term| Value::Text(format!("%{}%", escape_sql_like(term)))),
        );
    }
}

fn best_ambiguous_callee_context<'context>(
    candidate: &CalleeImplementationCandidate,
    contexts: &'context [AmbiguousCalleeContext],
) -> Option<(&'context AmbiguousCalleeContext, f64)> {
    contexts
        .iter()
        .filter_map(|context| {
            let score = ambiguous_callee_context_score(candidate, context);
            (score > 0.0).then_some((context, score))
        })
        .max_by(|(_, left), (_, right)| left.total_cmp(right))
}

fn ambiguous_callee_context_score(
    candidate: &CalleeImplementationCandidate,
    context: &AmbiguousCalleeContext,
) -> f64 {
    if callable_leaf_name(&context.callee_name).as_deref() != Some(candidate.name.as_str())
        || candidate.language_id != context.language_id
    {
        return 0.0;
    }

    if let Some(contract) = &context.java_return
        && (!(candidate.path == context.path || same_parent_path(&candidate.path, &context.path))
            || !java_chains::is_override(candidate, contract))
    {
        return 0.0;
    }

    let mut score = 0.6;
    if candidate.path == context.path {
        score += 2.4;
    } else if same_parent_path(&candidate.path, &context.path) {
        score += 1.5;
    }
    if specific_target_hint_matches_candidate(context.target_hint.as_deref(), candidate) {
        score += 2.2;
    }
    if caller_context_mentions_candidate(context, candidate) {
        score += 1.0;
    }

    if score >= AMBIGUOUS_CALLEE_CONTEXT_MIN_SCORE {
        score
    } else {
        0.0
    }
}

fn ambiguous_callee_implementation_score(
    candidate: &CalleeImplementationCandidate,
    query_has_test_intent: bool,
    context_score: f64,
) -> f64 {
    let body = candidate.body_excerpt.as_deref().unwrap_or_default();
    let concrete_body = body_contains_executable_implementation(body, &candidate.name);
    let source_bonus = if !path_looks_like_test_or_benchmark(&candidate.path) {
        1.0
    } else if query_has_test_intent {
        0.0
    } else {
        -4.0
    };
    let parse_bonus = (candidate.parse_status == "parsed") as u8 as f64 * 0.25;
    let body_bonus = if concrete_body { 2.2 } else { 0.0 };

    (AMBIGUOUS_CALLEE_IMPLEMENTATION_BASE_SCORE
        + context_score
        + source_bonus
        + parse_bonus
        + body_bonus)
        .min(AMBIGUOUS_CALLEE_IMPLEMENTATION_MAX_SCORE)
}

fn body_contains_executable_implementation(body: &str, name: &str) -> bool {
    body.contains('{')
        && body.contains('}')
        && body.contains(name)
        && (body.contains("return ") || body.contains("=>") || body.contains("->"))
}

fn ambiguous_callee_implementation_excerpt(
    caller: &str,
    callee: &str,
    signature: &str,
    body_excerpt: Option<&str>,
    receiver_call: Option<&str>,
) -> String {
    let body = body_excerpt
        .map(str::trim)
        .filter(|body| !body.is_empty())
        .unwrap_or(signature);
    let body = compact_excerpt(body);
    match receiver_call {
        Some(target) => format!("Possible implementation of {target} called from {caller}\n{body}"),
        None => format!("{caller} calls {callee}: {body}"),
    }
}

fn compact_excerpt(body: &str) -> String {
    body.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(12)
        .collect::<Vec<_>>()
        .join(" ")
}

fn parent_path(path: &str) -> Option<&str> {
    path.rsplit_once('/')
        .map(|(parent, _)| parent)
        .filter(|parent| !parent.is_empty())
}

fn same_parent_path(left: &str, right: &str) -> bool {
    parent_path(left)
        .zip(parent_path(right))
        .is_some_and(|(left, right)| left == right)
}

fn callable_leaf_name(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let mut end = trimmed.len();
    while end > 0 {
        let Some((index, character)) = trimmed[..end].char_indices().next_back() else {
            break;
        };
        if callable_identifier_character(character) {
            break;
        }
        end = index;
    }
    let mut start = end;
    while start > 0 {
        let Some((index, character)) = trimmed[..start].char_indices().next_back() else {
            break;
        };
        if !callable_identifier_character(character) {
            break;
        }
        start = index;
    }

    (start < end).then(|| trimmed[start..end].to_owned())
}

fn callable_identifier_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '$')
}

fn specific_target_hint_matches_candidate(
    target_hint: Option<&str>,
    candidate: &CalleeImplementationCandidate,
) -> bool {
    let specific_terms = specific_target_hint_terms(target_hint, &candidate.name);
    if specific_terms.is_empty() {
        return false;
    }
    let candidate_terms = identifier_terms(&format!(
        "{} {} {}",
        candidate.canonical_symbol_id, candidate.signature, candidate.path
    ));

    specific_terms
        .iter()
        .all(|term| candidate_terms.iter().any(|candidate| candidate == term))
}

fn specific_target_hint_terms(target_hint: Option<&str>, callee_name: &str) -> Vec<String> {
    let Some(target_hint) = target_hint.map(str::trim).filter(|hint| !hint.is_empty()) else {
        return Vec::new();
    };
    let name_terms = identifier_terms(callee_name);
    identifier_terms(target_hint)
        .into_iter()
        .filter(|term| !name_terms.iter().any(|name_term| name_term == term))
        .collect()
}

fn caller_context_mentions_candidate(
    context: &AmbiguousCalleeContext,
    candidate: &CalleeImplementationCandidate,
) -> bool {
    let context_text = [
        context.caller_name.as_deref().unwrap_or_default(),
        context.caller_signature.as_deref().unwrap_or_default(),
        context.caller_excerpt.as_deref().unwrap_or_default(),
        context
            .caller_canonical_symbol_id
            .as_deref()
            .unwrap_or_default(),
    ]
    .join(" ");
    if context_text.trim().is_empty() {
        return false;
    }
    if path_stem(&candidate.path)
        .is_some_and(|stem| stem.len() >= 4 && contains_identifier_surface(&context_text, stem))
    {
        return true;
    }

    let context_terms = identifier_terms(&context_text);
    let candidate_terms = candidate_identity_terms(candidate);
    let matched_terms = candidate_terms
        .iter()
        .filter(|term| {
            context_terms
                .iter()
                .any(|context_term| context_term == *term)
        })
        .take(2)
        .count();

    matched_terms >= 2
}

fn candidate_identity_terms(candidate: &CalleeImplementationCandidate) -> Vec<String> {
    let name_terms = identifier_terms(&candidate.name);
    identifier_terms(&format!(
        "{} {} {}",
        candidate.canonical_symbol_id, candidate.signature, candidate.path
    ))
    .into_iter()
    .filter(|term| term.len() >= 4)
    .filter(|term| !name_terms.iter().any(|name_term| name_term == term))
    .filter(|term| {
        !matches!(
            term.as_str(),
            "java" | "main" | "src" | "source" | "function" | "method" | "repo"
        )
    })
    .collect()
}

fn path_stem(path: &str) -> Option<&str> {
    let file_name = path.rsplit('/').next().unwrap_or(path);
    file_name
        .rsplit_once('.')
        .map_or(Some(file_name), |(stem, _)| {
            (!stem.is_empty()).then_some(stem)
        })
}

fn contains_identifier_surface(haystack: &str, needle: &str) -> bool {
    let haystack = haystack.to_ascii_lowercase();
    let needle = needle.to_ascii_lowercase();
    haystack.contains(&needle)
}

fn identifier_terms(value: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let mut current = String::new();
    for character in value.chars() {
        if character.is_ascii_alphanumeric() {
            current.push(character);
        } else {
            push_identifier_token(&current, &mut terms);
            current.clear();
        }
    }
    push_identifier_token(&current, &mut terms);

    terms
}

fn push_identifier_token(token: &str, terms: &mut Vec<String>) {
    if token.is_empty() {
        return;
    }
    let normalized = token.to_ascii_lowercase();
    push_unique_term(&normalized, terms);
    push_camel_terms(token, terms);
}

fn push_camel_terms(token: &str, terms: &mut Vec<String>) {
    let mut current = String::new();
    for character in token.chars() {
        if character.is_ascii_uppercase() && !current.is_empty() {
            push_unique_term(&current.to_ascii_lowercase(), terms);
            current.clear();
        }
        current.push(character);
    }
    push_unique_term(&current.to_ascii_lowercase(), terms);
}

fn push_unique_term(term: &str, terms: &mut Vec<String>) {
    if term.len() >= 2 && !terms.iter().any(|existing| existing == term) {
        terms.push(term.to_owned());
    }
}

#[cfg(test)]
#[path = "ambiguous_callees_tests.rs"]
mod ambiguous_callees_tests;

#[cfg(test)]
#[path = "ambiguous_generated_tests.rs"]
mod ambiguous_generated_tests;

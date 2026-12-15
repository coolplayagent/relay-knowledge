use crate::{
    code::{
        SourceGrepMatch, path_filter_allows, simple_source_identifier, source_line_defines_identity,
    },
    domain::{CodeRepositoryStatus, CodeRetrievalHit, CodeRetrievalLayer, CodeRetrievalRequest},
};

const MAX_DEFINITION_SOURCE_CANDIDATE_PATHS: usize = 8;

pub(super) fn source_identifier_ranges<'a>(
    line: &'a str,
    identity: &'a str,
) -> impl Iterator<Item = (usize, usize)> + 'a {
    line.match_indices(identity).filter_map(|(start, _)| {
        let end = start + identity.len();
        let has_start_boundary = line.get(..start).is_some_and(|prefix| {
            prefix
                .chars()
                .next_back()
                .is_none_or(|character| !source_identifier_char(character))
        });
        let has_end_boundary = line.get(end..).is_some_and(|suffix| {
            suffix
                .chars()
                .next()
                .is_none_or(|character| !source_identifier_char(character))
        });
        (has_start_boundary && has_end_boundary).then_some((start, end))
    })
}

pub(super) fn source_identifier_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

pub(super) fn definition_source_candidate_paths(
    request: &CodeRetrievalRequest,
    results: &[CodeRetrievalHit],
    identity: &str,
    path_filters: &[String],
) -> Vec<String> {
    let mut paths = Vec::new();
    for hit in results {
        if path_filter_allows(&hit.path, path_filters) && hit_mentions_identity(hit, identity) {
            push_candidate_path(&mut paths, &hit.path);
        }
    }
    for path in &request.repository.path_filters {
        if path_filter_allows(path, path_filters) && exact_file_filter(path) {
            push_candidate_path(&mut paths, path);
        }
    }
    paths.truncate(MAX_DEFINITION_SOURCE_CANDIDATE_PATHS);

    paths
}

fn hit_mentions_identity(hit: &CodeRetrievalHit, identity: &str) -> bool {
    hit.excerpt.contains(identity)
        || hit
            .canonical_symbol_id
            .as_deref()
            .is_some_and(|symbol_id| symbol_id.contains(identity))
}

pub(super) fn hybrid_results_cover_identity(results: &[CodeRetrievalHit], identity: &str) -> bool {
    results.iter().any(|hit| {
        hit.retrieval_layers.iter().any(|layer| {
            matches!(
                layer,
                CodeRetrievalLayer::Symbol | CodeRetrievalLayer::Definition
            )
        }) && (hit
            .canonical_symbol_id
            .as_deref()
            .is_some_and(|symbol_id| canonical_symbol_leaf_matches(symbol_id, identity))
            || hit
                .excerpt
                .lines()
                .any(|line| source_identifier_ranges(line, identity).next().is_some()))
    })
}

pub(super) fn same_publication(status: &CodeRepositoryStatus, hit: &CodeRetrievalHit) -> bool {
    hit.repository_id == status.repository_id
        && Some(&hit.scope_id) == status.last_indexed_scope_id.as_ref()
        && Some(&hit.resolved_commit_sha) == status.last_indexed_commit.as_ref()
        && Some(&hit.tree_hash) == status.tree_hash.as_ref()
}

fn indexed_declaration_id<'a>(
    status: &CodeRepositoryStatus,
    hit: &'a CodeRetrievalHit,
) -> Option<&'a str> {
    if same_publication(status, hit)
        && hit.symbol_snapshot_id.is_some()
        && hit.retrieval_layers.contains(&CodeRetrievalLayer::Symbol)
        && hit
            .retrieval_layers
            .contains(&CodeRetrievalLayer::Definition)
    {
        hit.canonical_symbol_id.as_deref()
    } else {
        None
    }
}

pub(super) fn exact_definition_score(
    status: &CodeRepositoryStatus,
    results: &[CodeRetrievalHit],
    query: &str,
) -> Option<f64> {
    if !simple_source_identifier(query) {
        return None;
    }
    results
        .iter()
        .filter(|hit| {
            indexed_declaration_id(status, hit)
                .is_some_and(|id| canonical_symbol_leaf_matches(id, query))
        })
        .map(|hit| hit.score)
        .max_by(f64::total_cmp)
}

/// A leaf-only search cannot establish the owner of another declaration.
/// Require complete name segments so that `Pool.get` never matches `FastPool.get`.
pub(super) fn has_qualified_definition(
    status: &CodeRepositoryStatus,
    results: &[CodeRetrievalHit],
    query: &str,
) -> bool {
    if !(query.contains('.') || query.contains("::"))
        || !query
            .split("::")
            .flat_map(|part| part.split('.'))
            .all(simple_source_identifier)
    {
        return false;
    }
    results
        .iter()
        .filter_map(|hit| indexed_declaration_id(status, hit))
        .any(|id| {
            let Some((repository, qualified)) = id
                .strip_prefix("repo://")
                .and_then(|value| value.split_once('/'))
            else {
                return false;
            };
            if repository != status.repository_id {
                return false;
            }
            let mut segments = qualified.rsplit("::").flat_map(|part| part.rsplit('.'));
            query
                .rsplit("::")
                .flat_map(|part| part.rsplit('.'))
                .all(|name| segments.next() == Some(name))
        })
}

/// A source search can return an identifier where the index holds a whole
/// declaration. Only combine them when one symbol accounts for that location.
pub(super) fn indexed_definition_for_match<'a>(
    status: &CodeRepositoryStatus,
    results: &'a mut [CodeRetrievalHit],
    matched: &SourceGrepMatch,
    identity: &str,
) -> Option<&'a mut CodeRetrievalHit> {
    if identity.is_empty()
        || matched.line_range.start != matched.line_range.end
        || matched
            .byte_range
            .end
            .checked_sub(matched.byte_range.start)? as usize
            != identity.len()
    {
        return None;
    }
    let mut candidates = results.iter_mut().filter(|hit| {
        hit.path == matched.path
            && hit.line_range.start == matched.line_range.start
            && hit.byte_range.start <= matched.byte_range.start
            && matched.byte_range.end <= hit.byte_range.end
            && indexed_declaration_id(status, hit)
                .is_some_and(|id| canonical_symbol_leaf_matches(id, identity))
    });
    let candidate = candidates.next()?;
    candidates.next().is_none().then_some(candidate)
}

fn canonical_symbol_leaf_matches(canonical_symbol_id: &str, identity: &str) -> bool {
    canonical_symbol_id
        .rsplit(|character: char| !source_identifier_char(character))
        .find(|term| !term.is_empty())
        .is_some_and(|leaf| leaf == identity)
}

pub(super) fn push_candidate_path(paths: &mut Vec<String>, path: &str) {
    let normalized = normalize_filter_path(path);
    if !normalized.is_empty() && !paths.iter().any(|existing| existing == normalized) {
        paths.push(normalized.to_owned());
    }
}

pub(super) fn exact_file_filter(path: &str) -> bool {
    let path = normalize_filter_path(path);
    !path.is_empty()
        && path
            .rsplit('/')
            .next()
            .is_some_and(|name| name.contains('.'))
        && !path.ends_with('/')
}

pub(super) fn normalize_filter_path(path: &str) -> &str {
    let mut path = path.trim_end_matches(['/', '\\']);
    while let Some(stripped) = path.strip_prefix("./") {
        path = stripped;
    }

    path
}

pub(super) fn results_define_identity(results: &[CodeRetrievalHit], identity: &str) -> bool {
    results.iter().any(|hit| {
        hit.excerpt
            .lines()
            .map(str::trim)
            .any(|line| source_line_defines_identity(line, identity))
    })
}

pub(super) fn definition_identity(query: &str) -> Option<String> {
    let mut identity = None;
    for raw_token in query.split_whitespace().map(str::trim) {
        if raw_token.contains('/') || raw_token.contains('\\') {
            continue;
        }
        let terms = raw_token
            .split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
            .filter(|term| !term.is_empty())
            .collect::<Vec<_>>();
        if let Some(term) = terms.last().filter(|term| simple_source_identifier(term)) {
            identity = Some((*term).to_owned());
        }
    }

    identity
}

pub(super) fn source_grep_identity(query: &str) -> Option<String> {
    let identity = definition_identity(query)?;
    (query.split_whitespace().count() == 1).then_some(identity)
}

pub(super) fn reference_grep_query(query: &str) -> Option<String> {
    source_grep_identity(query).or_else(|| leading_source_identifier(query))
}

fn leading_source_identifier(query: &str) -> Option<String> {
    for raw_token in query.split_whitespace().map(str::trim) {
        if raw_token.contains('/') || raw_token.contains('\\') {
            continue;
        }
        let token = raw_token.trim_matches(|character: char| {
            !(character.is_ascii_alphanumeric()
                || character == '_'
                || character == '.'
                || character == ':')
        });
        if token.is_empty() {
            continue;
        }
        if (token.contains('.') || token.contains("::"))
            && token
                .split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
                .filter(|term| simple_source_identifier(term))
                .count()
                >= 2
        {
            return Some(token.to_owned());
        }
        if let Some(term) = token
            .split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
            .find(|term| term.len() >= 3 && simple_source_identifier(term))
        {
            return Some(term.to_owned());
        }
    }

    None
}

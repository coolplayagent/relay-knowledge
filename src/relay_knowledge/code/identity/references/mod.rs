//! Resolves reference targets against enriched symbol identities.

use std::collections::BTreeMap;

use crate::domain::{
    RepositoryCodeReferenceRecord, RepositoryCodeSymbolRecord,
    code_call_targets::{
        CallTargetMatch, NativeTargets, call_target_name_candidates, callable_definition_symbol,
        go_source_path, java_source_path, java_static_target,
    },
};

pub(in crate::code) fn resolve_reference_targets(
    symbols: &[RepositoryCodeSymbolRecord],
    references: &mut [RepositoryCodeReferenceRecord],
) {
    let mut by_name = BTreeMap::<&str, Vec<&RepositoryCodeSymbolRecord>>::new();
    let mut by_name_and_path = BTreeMap::<(&str, &str), Vec<&RepositoryCodeSymbolRecord>>::new();
    let mut java_targets = BTreeMap::<String, Vec<&RepositoryCodeSymbolRecord>>::new();
    for symbol in symbols {
        if let Some(name) = java_static_target(
            &symbol.language_id,
            &symbol.name,
            symbol.type_owner.as_ref(),
        ) {
            java_targets.entry(name).or_default().push(symbol);
        }
        by_name.entry(&symbol.name).or_default().push(symbol);
        by_name_and_path
            .entry((symbol.name.as_str(), symbol.path.as_str()))
            .or_default()
            .push(symbol);
    }
    let native_targets = by_name
        .iter()
        .filter_map(|(name, symbols)| {
            let targets = NativeTargets::select(symbols.iter().map(|symbol| {
                (
                    symbol.language_id.as_str(),
                    symbol.kind.as_str(),
                    symbol.signature.as_str(),
                    symbol.path.as_str(),
                )
            }))?;
            Some((*name, targets))
        })
        .collect::<BTreeMap<_, _>>();
    for reference in references {
        if reference.kind == "call"
            && matches!(reference.confidence_tier.as_str(), "extracted" | "exact")
            && reference.target_hint.is_some()
        {
            continue;
        }
        if reference.target_hint.is_none()
            || !java_source_path(&reference.path)
            || !reference.name.contains('.')
        {
            reference.target_hint = Some(reference.name.clone());
        }
        let resolution = if reference.kind == "call"
            && java_source_path(&reference.path)
            && reference.name.contains('.')
        {
            match java_targets.get(&reference.name).map(Vec::as_slice) {
                Some([symbol]) => Resolution::Resolved(symbol, reference.name.clone()),
                Some([_, _, ..]) => Resolution::Ambiguous(reference.name.clone()),
                _ => Resolution::Unresolved,
            }
        } else if reference.kind == "call"
            && go_source_path(&reference.path)
            && reference.name.starts_with("C.")
        {
            let leaf = &reference.name[2..];
            match native_targets.get(leaf).map(|targets| targets.cgo) {
                Some(CallTargetMatch::Unique(i)) => {
                    Resolution::Resolved(by_name[leaf][i], reference.name.clone())
                }
                Some(CallTargetMatch::Ambiguous) => Resolution::Ambiguous(reference.name.clone()),
                _ => Resolution::Unresolved,
            }
        } else if reference.kind == "call" {
            resolve_call_reference_target(reference, &by_name, &native_targets)
        } else {
            resolve_reference(reference, &by_name, &by_name_and_path)
        };
        match resolution {
            Resolution::Resolved(symbol, target_hint) => {
                reference.target_symbol_snapshot_id = Some(symbol.symbol_snapshot_id.clone());
                reference.target_hint = Some(target_hint);
                reference.resolution_state = "resolved".to_owned();
                reference.confidence_basis_points = 8_000;
                reference.confidence_tier = "inferred".to_owned();
            }
            Resolution::Ambiguous(target_hint) => {
                reference.target_symbol_snapshot_id = None;
                reference.target_hint = Some(target_hint);
                reference.resolution_state = "ambiguous".to_owned();
                reference.confidence_basis_points = 5_000;
                reference.confidence_tier = "ambiguous".to_owned();
            }
            Resolution::Unresolved => {
                reference.target_symbol_snapshot_id = None;
                reference.resolution_state = "unresolved".to_owned();
                reference.confidence_basis_points = 2_500;
                reference.confidence_tier = "ambiguous".to_owned();
            }
        }
    }
}

enum Resolution<'a> {
    Resolved(&'a RepositoryCodeSymbolRecord, String),
    Ambiguous(String),
    Unresolved,
}

fn resolve_reference<'a>(
    reference: &RepositoryCodeReferenceRecord,
    by_name: &BTreeMap<&str, Vec<&'a RepositoryCodeSymbolRecord>>,
    by_name_and_path: &BTreeMap<(&str, &str), Vec<&'a RepositoryCodeSymbolRecord>>,
) -> Resolution<'a> {
    let candidates = by_name
        .get(reference.name.as_str())
        .map(std::vec::Vec::as_slice);
    let same_path_candidates = by_name_and_path
        .get(&(reference.name.as_str(), reference.path.as_str()))
        .map(std::vec::Vec::as_slice);
    if matches!(reference.kind.as_str(), "target" | "variable")
        && make_reference_path(&reference.path)
    {
        return resolve_same_path_reference_target(
            reference.name.as_str(),
            compatible_scoped_symbols(same_path_candidates, &reference.kind).as_deref(),
        );
    }
    if reference.kind == "variable" && cmake_reference_path(&reference.path) {
        return resolve_same_path_reference_target(
            reference.name.as_str(),
            compatible_scoped_symbols(same_path_candidates, &reference.kind).as_deref(),
        );
    }
    if reference.kind == "stage" && dockerfile_reference_path(&reference.path) {
        return resolve_same_path_reference_target(
            reference.name.as_str(),
            compatible_scoped_symbols(same_path_candidates, &reference.kind).as_deref(),
        );
    }
    if reference.kind == "template" {
        return resolve_reference_target(
            reference.name.as_str(),
            compatible_template_symbols(candidates, &reference.path).as_deref(),
            compatible_template_symbols(same_path_candidates, &reference.path).as_deref(),
        );
    }
    if scoped_reference_kind(&reference.kind) {
        return resolve_reference_target(
            reference.name.as_str(),
            compatible_scoped_symbols(candidates, &reference.kind).as_deref(),
            compatible_scoped_symbols(same_path_candidates, &reference.kind).as_deref(),
        );
    }

    resolve_reference_target(reference.name.as_str(), candidates, same_path_candidates)
}

fn scoped_reference_kind(kind: &str) -> bool {
    matches!(kind, "target" | "variable" | "dependency" | "template")
}

fn make_reference_path(path: &str) -> bool {
    let file_name = path.rsplit('/').next().unwrap_or(path);
    matches!(file_name, "Makefile" | "GNUmakefile" | "BSDmakefile") || file_name.ends_with(".mk")
}

fn cmake_reference_path(path: &str) -> bool {
    path.rsplit('/').next().unwrap_or(path) == "CMakeLists.txt" || path.ends_with(".cmake")
}

fn dockerfile_reference_path(path: &str) -> bool {
    let file_name = path.rsplit('/').next().unwrap_or(path);
    matches!(file_name, "Dockerfile" | "Containerfile")
        || file_name.starts_with("Dockerfile.")
        || file_name.starts_with("Containerfile.")
        || file_name.ends_with(".Dockerfile")
        || file_name.ends_with(".Containerfile")
}

fn compatible_template_symbols<'a>(
    candidates: Option<&[&'a RepositoryCodeSymbolRecord]>,
    reference_path: &str,
) -> Option<Vec<&'a RepositoryCodeSymbolRecord>> {
    let candidates = compatible_scoped_symbols(candidates, "template")?;
    let Some(template_root) = nearest_template_root(reference_path) else {
        return Some(candidates);
    };
    let symbols = candidates
        .into_iter()
        .filter(|symbol| path_in_directory_tree(&symbol.path, template_root))
        .collect::<Vec<_>>();

    (!symbols.is_empty()).then_some(symbols)
}

fn compatible_scoped_symbols<'a>(
    candidates: Option<&[&'a RepositoryCodeSymbolRecord]>,
    reference_kind: &str,
) -> Option<Vec<&'a RepositoryCodeSymbolRecord>> {
    let symbols = candidates?
        .iter()
        .copied()
        .filter(|symbol| scoped_symbol_matches(reference_kind, &symbol.kind))
        .collect::<Vec<_>>();
    (!symbols.is_empty()).then_some(symbols)
}

fn scoped_symbol_matches(reference_kind: &str, symbol_kind: &str) -> bool {
    match reference_kind {
        "dependency" => matches!(symbol_kind, "dependency" | "module"),
        _ => symbol_kind == reference_kind,
    }
}

fn nearest_template_root(path: &str) -> Option<&str> {
    let mut root_end = None;
    let mut offset = 0usize;
    for segment in path.split('/') {
        let end = offset + segment.len();
        if segment == "templates" {
            root_end = Some(end);
        }
        offset = end + 1;
    }

    root_end.map(|end| &path[..end])
}

fn path_in_directory_tree(path: &str, directory: &str) -> bool {
    path == directory
        || path
            .strip_prefix(directory)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn resolve_call_reference_target<'a>(
    reference: &RepositoryCodeReferenceRecord,
    by_name: &BTreeMap<&str, Vec<&'a RepositoryCodeSymbolRecord>>,
    native_targets: &BTreeMap<&str, NativeTargets>,
) -> Resolution<'a> {
    let candidates = call_target_name_candidates(&reference.name, &reference.path);
    let mut ambiguous_target_hint = None;
    let mut deferred_resolution = None;
    for (position, candidate) in candidates.iter().enumerate() {
        let target_hint = call_target_hint(&reference.name, candidate);
        let has_alias_fallback = position + 1 < candidates.len();
        if position > 0 && crate::domain::code_call_targets::rust_source_path(&reference.path) {
            match native_targets
                .get(candidate.as_str())
                .map(|targets| targets.rust_ffi)
            {
                Some(CallTargetMatch::Unique(i)) => {
                    return Resolution::Resolved(by_name[candidate.as_str()][i], target_hint);
                }
                Some(CallTargetMatch::Ambiguous) => return Resolution::Ambiguous(target_hint),
                _ => continue,
            }
        }
        let Some(symbols) = by_name.get(candidate.as_str()) else {
            continue;
        };
        let selection = CallTargetMatch::select_value(
            &reference.path,
            symbols.iter().map(|symbol| {
                (
                    symbol.language_id.as_str(),
                    symbol.kind.as_str(),
                    symbol.signature.as_str(),
                    symbol.path.as_str(),
                )
            }),
        );
        match selection {
            CallTargetMatch::Ambiguous => {
                ambiguous_target_hint.get_or_insert(target_hint);
            }
            CallTargetMatch::Unique(index) => {
                let symbol = symbols[index];
                if has_alias_fallback
                    && !callable_definition_symbol(&symbol.kind, &symbol.signature)
                {
                    deferred_resolution.get_or_insert((symbol, target_hint));
                    continue;
                }
                return Resolution::Resolved(symbol, target_hint);
            }
            CallTargetMatch::Missing => {}
        }
    }

    if let Some(target_hint) = ambiguous_target_hint {
        return Resolution::Ambiguous(target_hint);
    }
    deferred_resolution.map_or(Resolution::Unresolved, |(symbol, target_hint)| {
        Resolution::Resolved(symbol, target_hint)
    })
}

fn call_target_hint(reference_name: &str, candidate: &str) -> String {
    if candidate == reference_name {
        candidate.to_owned()
    } else {
        reference_name.to_owned()
    }
}

fn resolve_reference_target<'a>(
    target_hint: &str,
    candidates: Option<&[&'a RepositoryCodeSymbolRecord]>,
    same_path_candidates: Option<&[&'a RepositoryCodeSymbolRecord]>,
) -> Resolution<'a> {
    let Some(candidates) = candidates else {
        return Resolution::Unresolved;
    };
    if candidates.len() == 1 {
        return Resolution::Resolved(candidates[0], target_hint.to_owned());
    }

    if let Some(same_path) = same_path_candidates.and_then(unique_candidate) {
        return Resolution::Resolved(same_path, target_hint.to_owned());
    }

    Resolution::Ambiguous(target_hint.to_owned())
}

fn resolve_same_path_reference_target<'a>(
    target_hint: &str,
    same_path_candidates: Option<&[&'a RepositoryCodeSymbolRecord]>,
) -> Resolution<'a> {
    let Some(candidates) = same_path_candidates else {
        return Resolution::Unresolved;
    };
    if let Some(same_path) = unique_candidate(candidates) {
        return Resolution::Resolved(same_path, target_hint.to_owned());
    }

    Resolution::Ambiguous(target_hint.to_owned())
}

fn unique_candidate<'a>(
    candidates: &[&'a RepositoryCodeSymbolRecord],
) -> Option<&'a RepositoryCodeSymbolRecord> {
    match candidates {
        [candidate] => Some(*candidate),
        _ => None,
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

//! Resolves call references against bounded callable-symbol candidates.

use std::collections::{BTreeMap, HashSet};

use rusqlite::{Transaction, params};

use super::call_pages::{CallInput, CallPages};
use crate::{
    domain::code_call_targets::{
        CallTargetMatch, NativeTargets, call_target_name_candidates, callable_definition_symbol,
        callable_target_symbol_kind, go_source_path, java_source_path, java_static_target,
    },
    storage::StorageError,
};

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

// Drain the active SELECT before mutating the same table. Both lookup keys
// (rowid and reference_id) remain unchanged throughout resolution.
const TARGET_PAGE_ROWS: usize = 1_024;

pub(super) fn resolve_references(
    transaction: &Transaction<'_>,
    source_scope: &str,
    row_budget: usize,
) -> Result<(), StorageError> {
    let mut pages = CallPages::new(
        transaction,
        source_scope,
        CallInput::References,
        row_budget.min(TARGET_PAGE_ROWS),
    )?;
    let mut select = pages.prepare(
        "SELECT reference_id, path, name, target_symbol_snapshot_id, target_hint,
                resolution_state, confidence_basis_points, confidence_tier",
        "",
        "AND kind = 'call'
         AND (target_hint IS NULL OR confidence_tier NOT IN ('extracted', 'exact'))",
    )?;
    let mut index = None;
    let mut references = Vec::new();
    let mut update = transaction.prepare(
        "
        UPDATE code_repository_references
        SET target_symbol_snapshot_id = ?3,
            target_hint = ?4,
            resolution_state = ?5,
            confidence_basis_points = ?6,
            confidence_tier = ?7
        WHERE source_scope = ?1 AND reference_id = ?2
        ",
    )?;
    while let Some(page) = pages.next_page()? {
        let rows = select.query_map(params![source_scope, page.first, page.last], |row| {
            Ok(CallReference {
                reference_id: row.get(0)?,
                path: row.get(1)?,
                name: row.get(2)?,
                target_symbol_snapshot_id: row.get(3)?,
                target_hint: row.get(4)?,
                resolution_state: row.get(5)?,
                confidence_basis_points: row.get(6)?,
                confidence_tier: row.get(7)?,
            })
        })?;
        for row in rows {
            references.push(row?);
        }
        if references.is_empty() {
            continue;
        }
        let index = match &index {
            Some(index) => index,
            None => index.insert(CallTargetIndex::load(transaction, source_scope)?),
        };
        for reference in references.drain(..) {
            match index.resolve(&reference.name, &reference.path) {
                TargetResolution::Resolved(symbol, target_hint) => {
                    update.execute(params![
                        source_scope,
                        reference.reference_id,
                        symbol.symbol_snapshot_id,
                        target_hint,
                        "resolved",
                        8_000_u16,
                        "inferred"
                    ])?;
                }
                TargetResolution::Ambiguous(target_hint) => {
                    if index.should_keep_existing_resolution(&reference)
                        || reference.is_ambiguous_baseline(&target_hint)
                    {
                        continue;
                    }
                    update.execute(params![
                        source_scope,
                        reference.reference_id,
                        Option::<String>::None,
                        target_hint,
                        "ambiguous",
                        5_000_u16,
                        "ambiguous"
                    ])?;
                }
                TargetResolution::Unresolved => {
                    if index.should_keep_existing_resolution(&reference)
                        || reference.is_unresolved_baseline()
                    {
                        continue;
                    }
                    update.execute(params![
                        source_scope,
                        reference.reference_id,
                        Option::<String>::None,
                        if java_source_path(&reference.path) {
                            reference.target_hint.as_deref().unwrap_or(&reference.name)
                        } else {
                            &reference.name
                        },
                        "unresolved",
                        2_500_u16,
                        "ambiguous"
                    ])?;
                }
            }
        }
    }

    Ok(())
}

struct CallTargetIndex {
    java_targets: BTreeMap<String, Vec<CallTargetSymbol>>,
    native_targets: BTreeMap<String, NativeTargets>,
    by_name: BTreeMap<String, Vec<CallTargetSymbol>>,
    callable_snapshot_ids: HashSet<String>,
}

#[derive(Clone)]
struct CallTargetSymbol {
    language_id: String,
    symbol_snapshot_id: String,
    path: String,
    kind: String,
    signature: String,
}

struct CallReference {
    reference_id: String,
    path: String,
    name: String,
    target_symbol_snapshot_id: Option<String>,
    target_hint: Option<String>,
    resolution_state: String,
    confidence_basis_points: u16,
    confidence_tier: String,
}

enum TargetResolution<'a> {
    Resolved(&'a CallTargetSymbol, String),
    Ambiguous(String),
    Unresolved,
}

impl CallTargetIndex {
    fn load(transaction: &Transaction<'_>, source_scope: &str) -> Result<Self, StorageError> {
        let mut statement = transaction.prepare(
            "
            SELECT symbol_snapshot_id, path, name, kind, signature, language_id,
                CASE WHEN language_id='java' AND length(CAST(type_owner_json AS BLOB))<=65536 THEN type_owner_json ELSE NULL END
            FROM code_repository_symbols
            WHERE source_scope = ?1
              AND kind IN (
                  'class',
                  'constructor',
                  'function',
                  'function_declaration',
                  'macro',
                  'method'
              )
            ",
        )?;
        let rows = statement.query_map(params![source_scope], |row| {
            let name: String = row.get(2)?;
            let symbol = CallTargetSymbol {
                symbol_snapshot_id: row.get(0)?,
                path: row.get(1)?,
                kind: row.get(3)?,
                signature: row.get(4)?,
                language_id: row.get(5)?,
            };
            let owner: Option<crate::domain::CodeTypeOwner> = row
                .get::<_, Option<String>>(6)?
                .map(|json| {
                    serde_json::from_str(&json).map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(
                            6,
                            rusqlite::types::Type::Text,
                            Box::new(error),
                        )
                    })
                })
                .transpose()?;
            let java_alias = java_static_target(&symbol.language_id, &name, owner.as_ref());
            Ok((name, symbol, java_alias))
        })?;
        let mut by_name = BTreeMap::<String, Vec<CallTargetSymbol>>::new();
        let mut callable_snapshot_ids = HashSet::new();
        let mut java_targets = BTreeMap::<String, Vec<CallTargetSymbol>>::new();
        for row in rows {
            let (name, symbol, java_alias) = row?;
            if let Some(name) = java_alias {
                java_targets.entry(name).or_default().push(symbol.clone());
            }
            if callable_target_symbol_kind(&symbol.kind) {
                callable_snapshot_ids.insert(symbol.symbol_snapshot_id.clone());
            }
            by_name.entry(name).or_default().push(symbol);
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
                Some((name.clone(), targets))
            })
            .collect::<BTreeMap<_, _>>();
        Ok(Self {
            java_targets,
            native_targets,
            by_name,
            callable_snapshot_ids,
        })
    }

    fn should_keep_existing_resolution(&self, reference: &CallReference) -> bool {
        reference.resolution_state == "resolved"
            && reference.confidence_basis_points > 8_000
            && reference
                .target_symbol_snapshot_id
                .as_deref()
                .is_some_and(|symbol_id| self.callable_snapshot_ids.contains(symbol_id))
    }

    fn resolve(&self, name: &str, reference_path: &str) -> TargetResolution<'_> {
        if java_source_path(reference_path) && name.contains('.') {
            return match self.java_targets.get(name).map(Vec::as_slice) {
                Some([symbol]) => TargetResolution::Resolved(symbol, name.to_owned()),
                Some([_, _, ..]) => TargetResolution::Ambiguous(name.to_owned()),
                _ => TargetResolution::Unresolved,
            };
        }
        if go_source_path(reference_path)
            && let Some(leaf) = name.strip_prefix("C.")
        {
            return match self.native_targets.get(leaf).map(|targets| targets.cgo) {
                Some(CallTargetMatch::Unique(i)) => {
                    TargetResolution::Resolved(&self.by_name[leaf][i], name.to_owned())
                }
                Some(CallTargetMatch::Ambiguous) => TargetResolution::Ambiguous(name.to_owned()),
                _ => TargetResolution::Unresolved,
            };
        }
        let candidates = call_target_name_candidates(name, reference_path);
        let mut ambiguous_target_hint = None;
        let mut deferred_resolution = None;
        for (position, candidate) in candidates.iter().enumerate() {
            let target_hint = call_target_hint(name, candidate);
            let has_alias_fallback = position + 1 < candidates.len();
            if position > 0 && crate::domain::code_call_targets::rust_source_path(reference_path) {
                match self
                    .native_targets
                    .get(candidate)
                    .map(|targets| targets.rust_ffi)
                {
                    Some(CallTargetMatch::Unique(i)) => {
                        return TargetResolution::Resolved(
                            &self.by_name[candidate][i],
                            target_hint,
                        );
                    }
                    Some(CallTargetMatch::Ambiguous) => {
                        return TargetResolution::Ambiguous(target_hint);
                    }
                    _ => continue,
                }
            }
            match self.resolve_candidate(candidate, reference_path) {
                TargetResolution::Unresolved => {}
                TargetResolution::Resolved(symbol, _) => {
                    if has_alias_fallback
                        && !callable_definition_symbol(&symbol.kind, &symbol.signature)
                    {
                        deferred_resolution.get_or_insert((symbol, target_hint));
                        continue;
                    }
                    return TargetResolution::Resolved(symbol, target_hint);
                }
                TargetResolution::Ambiguous(_) => {
                    ambiguous_target_hint.get_or_insert(target_hint);
                }
            }
        }

        if let Some(target_hint) = ambiguous_target_hint {
            return TargetResolution::Ambiguous(target_hint);
        }
        deferred_resolution.map_or(TargetResolution::Unresolved, |(symbol, target_hint)| {
            TargetResolution::Resolved(symbol, target_hint)
        })
    }

    fn resolve_candidate(&self, name: &str, reference_path: &str) -> TargetResolution<'_> {
        let Some(symbols) = self.by_name.get(name) else {
            return TargetResolution::Unresolved;
        };
        let selection = CallTargetMatch::select_value(
            reference_path,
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
            CallTargetMatch::Unique(i) => TargetResolution::Resolved(&symbols[i], name.to_owned()),
            CallTargetMatch::Ambiguous => TargetResolution::Ambiguous(name.to_owned()),
            CallTargetMatch::Missing => TargetResolution::Unresolved,
        }
    }
}

fn call_target_hint(reference_name: &str, candidate: &str) -> String {
    if candidate == reference_name {
        candidate.to_owned()
    } else {
        reference_name.to_owned()
    }
}

impl CallReference {
    fn is_unresolved_baseline(&self) -> bool {
        self.target_symbol_snapshot_id.is_none()
            && self.target_hint.as_deref() == Some(self.name.as_str())
            && self.resolution_state == "unresolved"
            && self.confidence_basis_points == 2_500
            && self.confidence_tier == "ambiguous"
    }

    fn is_ambiguous_baseline(&self, target_hint: &str) -> bool {
        self.target_symbol_snapshot_id.is_none()
            && self.target_hint.as_deref() == Some(target_hint)
            && self.resolution_state == "ambiguous"
            && self.confidence_basis_points == 5_000
            && self.confidence_tier == "ambiguous"
    }
}

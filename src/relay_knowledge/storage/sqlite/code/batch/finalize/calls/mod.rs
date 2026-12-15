//! Materializes finalized call edges and their searchable projection.

mod callers;

use rusqlite::{Transaction, params};

use super::{
    call_pages::{CallInput, CallPages},
    search_documents,
};
use crate::{
    domain::{CodeIndexResourceBudget, code_call_targets::materialized_call_name},
    identity::StableHasher64,
    storage::StorageError,
};

#[cfg(test)]
mod projection_tests;

pub(in crate::storage::sqlite::code::batch) fn rebuild(
    transaction: &Transaction<'_>,
    source_scope: &str,
    repository_id: &str,
    budget: CodeIndexResourceBudget,
) -> Result<(), StorageError> {
    transaction.execute(
        "DELETE FROM code_repository_calls WHERE source_scope = ?1",
        params![source_scope],
    )?;
    let mut callers = callers::Callers::new(transaction, source_scope, budget)?;
    let mut insert_call = transaction.prepare(
        "
        INSERT INTO code_repository_calls (
            repository_id, source_scope, call_id, file_id, path, caller_symbol_snapshot_id,
            caller_name, callee_symbol_snapshot_id, callee_name, target_hint,
            resolution_state, confidence_basis_points, confidence_tier, line_start, line_end, byte_start, byte_end
        )
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
        ",
    )?;
    let mut pages = CallPages::new(
        transaction,
        source_scope,
        CallInput::References,
        budget.max_rows_per_batch,
    )?;
    let mut select_references = pages.prepare(
        "SELECT fact.reference_id, fact.file_id, fact.path, fact.name, fact.line_start, fact.line_end,
                fact.target_symbol_snapshot_id, fact.target_hint, fact.resolution_state,
                fact.confidence_basis_points, fact.confidence_tier, fact.byte_start, fact.byte_end,
                callee.name",
        "LEFT JOIN code_repository_symbols callee
           ON callee.source_scope = fact.source_scope
          AND callee.symbol_snapshot_id = fact.target_symbol_snapshot_id",
        "AND fact.kind = 'call'",
    )?;
    let mut prefix = StableHasher64::new();
    hash_part(&mut prefix, repository_id);
    hash_part(&mut prefix, source_scope);
    while let Some(page) = pages.next_page()? {
        let mut references =
            select_references.query(params![source_scope, page.first, page.last])?;
        while let Some(row) = references.next()? {
            let reference = ReferenceKey::from_row(row)?;
            let caller = callers.at(reference.path, reference.byte_start)?;
            let callee_name = materialized_call_name(
                reference.callee_name,
                reference.name,
                reference.target_hint,
            );
            let mut hash = prefix;
            hash_part(&mut hash, reference.reference_id);
            hash_part(&mut hash, reference.path);
            hash_part(&mut hash, reference.name);
            hash_part(&mut hash, &reference.line_start.to_string());
            let call_id = format!("call:{:016x}", hash.finish());
            let inserted = insert_call.execute(params![
                repository_id,
                source_scope,
                call_id,
                reference.file_id,
                reference.path,
                caller.map(|symbol| symbol.symbol_snapshot_id.as_str()),
                caller.map(|symbol| symbol.name.as_str()),
                reference.target_symbol_snapshot_id,
                callee_name,
                reference.target_hint,
                reference.resolution_state,
                reference.confidence_basis_points,
                reference.confidence_tier,
                reference.line_start,
                reference.line_end,
                reference.byte_start,
                reference.byte_end,
            ])?;
            if inserted != 1 {
                return Err(StorageError::Invariant(format!(
                    "call edge for reference '{}' in scope '{source_scope}' was not inserted",
                    reference.reference_id
                )));
            }
        }
    }
    search_documents::rebuild_call_search_documents(
        transaction,
        source_scope,
        budget.max_rows_per_batch,
    )
}

#[derive(Debug)]
struct ReferenceKey<'row> {
    reference_id: &'row str,
    file_id: &'row str,
    path: &'row str,
    name: &'row str,
    line_start: u32,
    line_end: u32,
    target_symbol_snapshot_id: Option<&'row str>,
    target_hint: Option<&'row str>,
    resolution_state: &'row str,
    confidence_basis_points: u16,
    confidence_tier: &'row str,
    byte_start: u32,
    byte_end: u32,
    callee_name: Option<&'row str>,
}

impl<'row> ReferenceKey<'row> {
    fn from_row(row: &'row rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            reference_id: row.get_ref(0)?.as_str()?,
            file_id: row.get_ref(1)?.as_str()?,
            path: row.get_ref(2)?.as_str()?,
            name: row.get_ref(3)?.as_str()?,
            line_start: row.get(4)?,
            line_end: row.get(5)?,
            target_symbol_snapshot_id: row.get_ref(6)?.as_str_or_null()?,
            target_hint: row.get_ref(7)?.as_str_or_null()?,
            resolution_state: row.get_ref(8)?.as_str()?,
            confidence_basis_points: row.get(9)?,
            confidence_tier: row.get_ref(10)?.as_str()?,
            byte_start: row.get(11)?,
            byte_end: row.get(12)?,
            callee_name: row.get_ref(13)?.as_str_or_null()?,
        })
    }
}

// Call identities use length-prefixed fields. Hash the shared prefix once
// and extend a copy per site, preserving the byte format across re-indexes.
fn hash_part(hash: &mut StableHasher64, field: &str) {
    hash.update(&(field.len() as u64).to_le_bytes());
    hash.update(field.as_bytes());
}

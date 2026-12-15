use std::{cell::Cell, collections::BTreeSet};

use rusqlite::Connection;

use super::{
    CloneIdentity, all_clone_tables, base,
    page_budget::{MeasuredRow, PageBudget},
    page_control_bytes, progress, require_page_budget, table_count,
};
use crate::{domain::CodeIndexResourceBudget, storage::StorageError};

#[test]
fn durable_clone_plan_excludes_the_singleton_manifest() {
    let tables = all_clone_tables()
        .map(|table| table.table)
        .collect::<Vec<_>>();

    assert_eq!(tables.len(), table_count());
    assert!(tables.contains(&"code_repository_reference_search_groups"));
    assert!(!tables.contains(&"code_repository_reference_search_manifests"));
}

#[test]
fn dense_single_file_uses_the_persisted_actual_fact_proof() {
    let connection = proof_database(40_001, 8, 1_000_000);

    let proof = base::step_proof(&connection, "base").expect("exact proof should load");

    assert_eq!(proof.source_fact_row_upper_bound, 40_001);
    assert_eq!(
        proof.max_steps,
        40_001usize
            .checked_mul(5)
            .and_then(|value| value.checked_add(table_count() + 4))
            .expect("fixture proof should fit")
    );
}

#[test]
fn legacy_completed_checkpoint_without_an_actual_fact_proof_fails_closed() {
    let connection = proof_database(0, 150_000, 16 * 1024 * 1024);

    let error = base::step_proof(&connection, "base")
        .expect_err("an upgraded legacy scope must not infer facts from its batch budget");

    assert!(
        matches!(error, StorageError::CapacityExceeded(message) if message.contains("predates"))
    );
}

#[test]
fn scope_without_a_checkpoint_uses_the_same_typed_staging_fallback() {
    let connection = proof_database(1, 1, 1_000_000);

    let error = base::step_proof(&connection, "missing")
        .expect_err("a scope without an actual fact proof must not enter clone initialization");

    assert!(
        matches!(error, StorageError::CapacityExceeded(message) if message.contains("no durable fact-row proof"))
    );
}

#[test]
fn page_control_counts_long_scope_and_repository_in_both_durable_rows() {
    let budget = CodeIndexResourceBudget::new(8, 1_000_000, 16).expect("budget should validate");
    let short_progress = sample_progress("s", "r", budget);
    let short_identity = sample_identity("s", "r", budget);
    let long_scope = "s".repeat(257);
    let long_repository = "r".repeat(193);
    let long_progress = sample_progress(&long_scope, &long_repository, budget);
    let long_identity = sample_identity(&long_scope, &long_repository, budget);

    let short = page_control_bytes(&short_progress, &short_identity)
        .expect("short control surface should measure");
    let long = page_control_bytes(&long_progress, &long_identity)
        .expect("long control surface should measure");

    assert_eq!(
        long - short,
        2 * ((long_scope.len() - 1) + (long_repository.len() - 1))
    );
}

fn proof_database(
    committed_fact_row_count: usize,
    max_rows_per_batch: usize,
    max_bytes_per_batch: usize,
) -> Connection {
    let connection = Connection::open_in_memory().expect("database should open");
    connection
        .execute_batch(
            "CREATE TABLE code_repository_index_checkpoints (
                 source_scope TEXT PRIMARY KEY,
                 state TEXT NOT NULL,
                 committed_fact_row_count INTEGER NOT NULL,
                 resource_budget_json TEXT NOT NULL
             );",
        )
        .expect("proof schema should initialize");
    let budget = CodeIndexResourceBudget::new(1, max_bytes_per_batch, max_rows_per_batch)
        .expect("budget should validate");
    connection
        .execute(
            "INSERT INTO code_repository_index_checkpoints VALUES (?1, 'completed', ?2, ?3)",
            rusqlite::params![
                "base",
                committed_fact_row_count,
                serde_json::to_string(&budget).expect("budget should serialize")
            ],
        )
        .expect("proof should insert");
    connection
}

pub(super) fn sample_progress(
    source_scope: &str,
    repository_id: &str,
    budget: CodeIndexResourceBudget,
) -> progress::CloneProgress {
    progress::CloneProgress {
        source_scope: source_scope.to_owned(),
        repository_id: repository_id.to_owned(),
        base_scope: "base".to_owned(),
        task_id: "task".to_owned(),
        delta_digest: "digest".to_owned(),
        phase: progress::PHASE_TABLES.to_owned(),
        table_ordinal: 0,
        completed_page_ordinal: 0,
        cursor_key: None,
        cursor_tiebreaker: None,
        completed_table_ordinal: None,
        expected_table_rows: None,
        scanned_table_rows: 0,
        copied_table_rows: 0,
        scanned_total_rows: 0,
        copied_total_rows: 0,
        copied_total_bytes: 0,
        cloned_file_count: 0,
        cloned_symbol_count: 0,
        cloned_reference_count: 0,
        cloned_chunk_count: 0,
        cloned_diagnostic_count: 0,
        cloned_reference_group_count: 0,
        cloned_search_document_count: 0,
        base_manifest_reference_count: 0,
        base_manifest_group_count: 0,
        scanned_reference_occurrence_count: 0,
        scanned_reference_row_count: 0,
        scanned_reference_group_count: 0,
        scanned_reference_search_owner_count: 0,
        base_source_fact_row_upper_bound: 1,
        page_row_limit: budget.max_rows_per_batch,
        page_byte_limit: budget.max_bytes_per_batch,
    }
}

pub(super) fn sample_identity(
    source_scope: &str,
    repository_id: &str,
    resource_budget: CodeIndexResourceBudget,
) -> CloneIdentity {
    CloneIdentity {
        repository_id: repository_id.to_owned(),
        source_scope: source_scope.to_owned(),
        base_resolved_commit_sha: "base-commit".to_owned(),
        resolved_commit_sha: "next-commit".to_owned(),
        tree_hash: "next-tree".to_owned(),
        path_filters_json: "[]".to_owned(),
        language_filters_json: "[]".to_owned(),
        delta_digest: "digest".to_owned(),
        affected_paths: BTreeSet::new(),
        path_filters: Vec::new(),
        language_filters: Vec::new(),
        resource_budget,
    }
}

#[test]
fn code_index_persistence_performance_suite_clone_next_cursor_fits_without_rescans() {
    let connection = Connection::open_in_memory().unwrap();
    let mut statement = connection
        .prepare(
            "WITH RECURSIVE ids(n) AS (
           VALUES(1) UNION ALL SELECT n + 1 FROM ids WHERE n < 2049
         ) SELECT n FROM ids",
        )
        .unwrap();
    let budget = CodeIndexResourceBudget::default();
    let identity = sample_identity("target", "repo", budget);
    let mut current = sample_progress("target", "repo", budget);
    current.table_ordinal = 5;
    current.completed_table_ordinal = Some(4);
    current.expected_table_rows = Some(0);
    current.completed_page_ordinal = 8;
    current.scanned_total_rows = 12_000;
    let key = "k".repeat(21);
    let payload = 384;
    let old_control = page_control_bytes(&current, &identity).unwrap();
    current.page_byte_limit = old_control + 3 * 2048 * payload + key.len() - 1;
    let mut next = current.clone();
    next.completed_page_ordinal += 1;
    next.scanned_total_rows += 2048;
    next.cursor_key = Some(key.clone());
    assert_eq!(
        page_control_bytes(&next, &identity).unwrap() + 3 * 2048 * payload,
        current.page_byte_limit + 1
    );

    for extra in 0..=1 {
        current.page_byte_limit += extra;
        let visits = Cell::new(0);
        let probes = Cell::new(0);
        let allowed = PageBudget::new(&current, &identity, 2, 3)
            .unwrap()
            .select(
                &mut statement.query([]).unwrap(),
                |row| {
                    visits.set(visits.get() + 1);
                    let rowid = row.get(0)?;
                    Ok(MeasuredRow {
                        rowid,
                        bytes: payload,
                        excluded: rowid % 2 == 0,
                        references: 2,
                    })
                },
                |rowid| {
                    assert_eq!(rowid, 2048);
                    probes.set(probes.get() + 1);
                    Ok(key.len())
                },
            )
            .unwrap();
        let expected = 2047 + extra;
        assert_eq!(allowed.row_count, expected);
        assert_eq!(allowed.last_rowid, Some(expected as i64));
        assert_eq!(allowed.bytes, expected * payload);
        assert_eq!(allowed.excluded_count, expected / 2);
        assert_eq!(allowed.references, 2 * expected);
        assert_eq!(allowed.reference_bounds, Some((1, expected as i64)));
        assert!(allowed.has_more);
        assert_eq!(visits.get(), 2049);
        assert_eq!(probes.get(), 1);
    }
}

#[test]
fn clone_prefix_matches_actual_checkpoint_cost_for_variable_keys_and_end_of_source() {
    let connection = Connection::open_in_memory().unwrap();
    let mut statement = connection.prepare("VALUES (1), (2), (3), (4)").unwrap();
    let budget = CodeIndexResourceBudget::default();
    let identity = sample_identity("target", "repo", budget);
    // Variable keys, decimal growth of both counters, and a final row
    // whose key need not be stored at all when the source ends.
    let keys = ["a", "long second key", "z", "last key with spaces"];
    let sizes = [259, 275, 259, 289];
    for (phase, table, row_factor, byte_factor) in [
        (progress::PHASE_TABLES, 9, 2, 3),
        (progress::PHASE_TABLES, table_count() - 1, 2, 3),
        (progress::PHASE_SEARCH, table_count(), 4, 5),
    ] {
        let mut current = sample_progress("target", "repo", budget);
        current.phase = phase.to_owned();
        current.table_ordinal = table;
        current.completed_page_ordinal = 9;
        current.scanned_total_rows = 98;
        current.cursor_key = Some("previous".repeat(32));
        current.cursor_tiebreaker = Some("previous identifier".to_owned());
        let mut boundaries = Vec::new();
        for (index, key) in keys.iter().enumerate() {
            let mut next = current.clone();
            let count = index + 1;
            next.completed_page_ordinal += 1;
            next.scanned_total_rows += count;
            next.scanned_table_rows += count;
            next.cursor_key = Some((*key).to_owned());
            next.cursor_tiebreaker = Some("pair".to_owned());
            let bytes = sizes[..count].iter().sum::<usize>();
            boundaries.push((
                count,
                true,
                page_control_bytes(&next, &identity).unwrap() + bytes * byte_factor,
            ));
            if count == keys.len() {
                next.finish_source().unwrap();
                boundaries.push((
                    count,
                    false,
                    page_control_bytes(&next, &identity).unwrap() + bytes * byte_factor,
                ));
            }
        }
        for &(_, _, cost) in &boundaries {
            for limit in [cost - 1, cost, cost + 1] {
                current.page_byte_limit = limit;
                let expected = boundaries.iter().rev().find(|entry| entry.2 <= limit);
                let admitted = PageBudget::new(&current, &identity, row_factor, byte_factor)
                    .unwrap()
                    .select(
                        &mut statement.query([]).unwrap(),
                        |row| {
                            let rowid: usize = row.get(0)?;
                            Ok(MeasuredRow {
                                rowid: rowid as i64,
                                bytes: sizes[rowid - 1],
                                excluded: false,
                                references: 0,
                            })
                        },
                        |id| Ok(keys[id as usize - 1].len() + "pair".len()),
                    );
                if let Some(&(count, more, _)) = expected {
                    let admitted = admitted.unwrap();
                    assert_eq!(
                        (admitted.row_count, admitted.has_more),
                        (count, more),
                        "{phase}, {limit}"
                    );
                    let mut next = current.clone();
                    next.completed_page_ordinal += 1;
                    next.scanned_total_rows += count;
                    next.scanned_table_rows += count;
                    next.cursor_key = Some(keys[count - 1].to_owned());
                    next.cursor_tiebreaker = Some("pair".to_owned());
                    if !more {
                        next.finish_source().unwrap();
                    }
                    require_page_budget(
                        &next,
                        &identity,
                        count,
                        admitted.bytes,
                        row_factor,
                        byte_factor,
                    )
                    .unwrap();
                } else {
                    assert!(matches!(admitted, Err(StorageError::CapacityExceeded(_))));
                }
            }
        }
    }
}

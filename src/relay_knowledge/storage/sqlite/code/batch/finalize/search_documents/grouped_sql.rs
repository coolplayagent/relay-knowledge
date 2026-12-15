//! Static progress and page SQL for grouped reference-search finalization.

pub(super) const INITIALIZE_PROGRESS: &str =
    "INSERT INTO code_repository_reference_search_progress (
             source_scope, projection_version, stage, completed_page_ordinal, cleanup_cursor_rowid,
             cleanup_cursor_record_id,
             discovery_cursor_reference_id, build_cursor_group_id,
             expected_reference_count, cleanup_total_count, discovered_reference_count,
             discovered_group_count, build_total_count, cleaned_count, built_count,
             page_document_limit, page_byte_limit
         ) VALUES (?1, ?2, 'cleanup', 0, NULL, NULL, NULL, NULL, ?3, 0, 0, 0, 0, 0, 0, ?4, ?5)";

pub(super) const LOAD_PROGRESS: &str =
    "SELECT projection_version, stage, completed_page_ordinal, cleanup_cursor_rowid,
                    cleanup_cursor_record_id, discovery_cursor_reference_id, build_cursor_group_id,
                    expected_reference_count, cleanup_total_count,
                    discovered_reference_count, discovered_group_count, build_total_count,
                    cleaned_count, built_count, page_document_limit, page_byte_limit
             FROM code_repository_reference_search_progress WHERE source_scope = ?1";

pub(super) const CLEANUP_SCAN_FIRST: &str = "SELECT metadata.search_rowid,
         length(CAST(metadata.record_id AS BLOB)),
         length(CAST(search_row.source_scope AS BLOB))
         + length(CAST(search_row.document_kind AS BLOB))
         + length(CAST(search_row.record_id AS BLOB))
         + length(CAST(search_row.path AS BLOB))
         + length(CAST(search_row.language_id AS BLOB))
         + length(CAST(search_row.content AS BLOB))
         + length(CAST(metadata.source_scope AS BLOB))
         + length(CAST(metadata.document_kind AS BLOB))
         + length(CAST(metadata.record_id AS BLOB))
         + length(CAST(metadata.path AS BLOB))
         + coalesce(length(CAST(search_group.source_scope AS BLOB)), 0)
         + coalesce(length(CAST(search_group.group_id AS BLOB)), 0)
         + coalesce(length(CAST(search_group.name AS BLOB)), 0)
         + coalesce(length(CAST(search_group.kind AS BLOB)), 0)
         + coalesce(length(CAST(search_group.path AS BLOB)), 0)
         + coalesce(length(CAST(search_group.target_hint AS BLOB)), 0)
         + coalesce(length(CAST(search_group.language_id AS BLOB)), 0) + 180
     FROM code_repository_search_metadata metadata
     INNER JOIN code_repository_search search_row
        ON search_row.rowid = metadata.search_rowid
       AND search_row.source_scope = metadata.source_scope
       AND search_row.document_kind = metadata.document_kind
       AND search_row.record_id = metadata.record_id
       AND search_row.path = metadata.path
     LEFT JOIN code_repository_reference_search_groups search_group
       ON search_group.source_scope = metadata.source_scope
      AND search_group.group_id = metadata.record_id
      AND search_group.path = metadata.path
     WHERE metadata.source_scope = ?1 AND metadata.document_kind = 'reference'
     ORDER BY metadata.record_id LIMIT ?2";

pub(super) const CLEANUP_SCAN_AFTER: &str = "SELECT metadata.search_rowid,
         length(CAST(metadata.record_id AS BLOB)),
         length(CAST(search_row.source_scope AS BLOB))
         + length(CAST(search_row.document_kind AS BLOB))
         + length(CAST(search_row.record_id AS BLOB))
         + length(CAST(search_row.path AS BLOB))
         + length(CAST(search_row.language_id AS BLOB))
         + length(CAST(search_row.content AS BLOB))
         + length(CAST(metadata.source_scope AS BLOB))
         + length(CAST(metadata.document_kind AS BLOB))
         + length(CAST(metadata.record_id AS BLOB))
         + length(CAST(metadata.path AS BLOB))
         + coalesce(length(CAST(search_group.source_scope AS BLOB)), 0)
         + coalesce(length(CAST(search_group.group_id AS BLOB)), 0)
         + coalesce(length(CAST(search_group.name AS BLOB)), 0)
         + coalesce(length(CAST(search_group.kind AS BLOB)), 0)
         + coalesce(length(CAST(search_group.path AS BLOB)), 0)
         + coalesce(length(CAST(search_group.target_hint AS BLOB)), 0)
         + coalesce(length(CAST(search_group.language_id AS BLOB)), 0) + 180
     FROM code_repository_search_metadata metadata
     INNER JOIN code_repository_search search_row
        ON search_row.rowid = metadata.search_rowid
       AND search_row.source_scope = metadata.source_scope
       AND search_row.document_kind = metadata.document_kind
       AND search_row.record_id = metadata.record_id
       AND search_row.path = metadata.path
     LEFT JOIN code_repository_reference_search_groups search_group
       ON search_group.source_scope = metadata.source_scope
      AND search_group.group_id = metadata.record_id
      AND search_group.path = metadata.path
     WHERE metadata.source_scope = ?1 AND metadata.document_kind = 'reference'
       AND metadata.record_id > ?2
     ORDER BY metadata.record_id LIMIT ?3";

pub(super) const DISCOVERY_SCAN_FIRST: &str = "SELECT reference.rowid,
         length(CAST(reference.reference_id AS BLOB)),
         length(CAST(reference.source_scope AS BLOB))
         + length(CAST(reference.reference_id AS BLOB))
         + length(CAST(reference.name AS BLOB))
         + length(CAST(reference.kind AS BLOB))
         + length(CAST(reference.path AS BLOB))
         + length(CAST(coalesce(reference.target_hint, '') AS BLOB))
         + length(CAST(coalesce(file.language_id, '') AS BLOB)) + 81
     FROM code_repository_references reference
     LEFT JOIN code_repository_files file
       ON file.source_scope = reference.source_scope AND file.path = reference.path
     WHERE reference.source_scope = ?1
     ORDER BY reference.reference_id LIMIT ?2";

pub(super) const DISCOVERY_SCAN_AFTER: &str = "SELECT reference.rowid,
         length(CAST(reference.reference_id AS BLOB)),
         length(CAST(reference.source_scope AS BLOB))
         + length(CAST(reference.reference_id AS BLOB))
         + length(CAST(reference.name AS BLOB))
         + length(CAST(reference.kind AS BLOB))
         + length(CAST(reference.path AS BLOB))
         + length(CAST(coalesce(reference.target_hint, '') AS BLOB))
         + length(CAST(coalesce(file.language_id, '') AS BLOB)) + 81
     FROM code_repository_references reference
     LEFT JOIN code_repository_files file
       ON file.source_scope = reference.source_scope AND file.path = reference.path
     WHERE reference.source_scope = ?1 AND reference.reference_id > ?2
     ORDER BY reference.reference_id LIMIT ?3";

pub(super) const BUILD_SCAN_FIRST: &str = "SELECT search_group.rowid,
         length(CAST(search_group.group_id AS BLOB)),
         length(CAST(search_group.source_scope AS BLOB))
         + length(CAST('reference' AS BLOB))
         + length(CAST(search_group.group_id AS BLOB))
         + length(CAST(search_group.path AS BLOB))
         + length(CAST(search_group.language_id AS BLOB))
         + 4 * (length(CAST(search_group.name AS BLOB)) + 1
             + length(CAST(search_group.kind AS BLOB)) + 1
             + length(CAST(search_group.target_hint AS BLOB)) + 1
             + length(CAST(search_group.path AS BLOB)))
         + length(CAST(search_group.source_scope AS BLOB))
         + length(CAST('reference' AS BLOB))
         + length(CAST(search_group.group_id AS BLOB))
         + length(CAST(search_group.path AS BLOB)) + 108
     FROM code_repository_reference_search_groups search_group
     WHERE search_group.source_scope = ?1
     ORDER BY search_group.group_id LIMIT ?2";

pub(super) const BUILD_SCAN_AFTER: &str = "SELECT search_group.rowid,
         length(CAST(search_group.group_id AS BLOB)),
         length(CAST(search_group.source_scope AS BLOB))
         + length(CAST('reference' AS BLOB))
         + length(CAST(search_group.group_id AS BLOB))
         + length(CAST(search_group.path AS BLOB))
         + length(CAST(search_group.language_id AS BLOB))
         + 4 * (length(CAST(search_group.name AS BLOB)) + 1
             + length(CAST(search_group.kind AS BLOB)) + 1
             + length(CAST(search_group.target_hint AS BLOB)) + 1
             + length(CAST(search_group.path AS BLOB)))
         + length(CAST(search_group.source_scope AS BLOB))
         + length(CAST('reference' AS BLOB))
         + length(CAST(search_group.group_id AS BLOB))
         + length(CAST(search_group.path AS BLOB)) + 108
     FROM code_repository_reference_search_groups search_group
     WHERE search_group.source_scope = ?1 AND search_group.group_id > ?2
     ORDER BY search_group.group_id LIMIT ?3";

pub(super) const CLEANUP_FETCH_CURSOR: &str = "SELECT record_id
     FROM code_repository_search_metadata
     WHERE source_scope = ?1 AND document_kind = 'reference' AND search_rowid = ?2";
pub(super) const DISCOVERY_FETCH_CURSOR: &str = "SELECT reference_id
     FROM code_repository_references WHERE source_scope = ?1 AND rowid = ?2";
pub(super) const BUILD_FETCH_CURSOR: &str = "SELECT group_id
     FROM code_repository_reference_search_groups WHERE source_scope = ?1 AND rowid = ?2";

pub(super) const CLEANUP_GROUPS_FIRST: &str = "DELETE FROM code_repository_reference_search_groups
     WHERE source_scope = ?1 AND group_id IN (
         SELECT record_id FROM code_repository_search_metadata
         WHERE source_scope = ?1 AND document_kind = 'reference' AND record_id <= ?2
     )";
pub(super) const CLEANUP_GROUPS_AFTER: &str = "DELETE FROM code_repository_reference_search_groups
     WHERE source_scope = ?1 AND group_id IN (
         SELECT record_id FROM code_repository_search_metadata
         WHERE source_scope = ?1 AND document_kind = 'reference'
           AND record_id > ?2 AND record_id <= ?3
     )";
pub(super) const CLEANUP_SEARCH_FIRST: &str = "DELETE FROM code_repository_search
     WHERE rowid IN (
         SELECT search_rowid FROM code_repository_search_metadata
         WHERE source_scope = ?1 AND document_kind = 'reference' AND record_id <= ?2
     )";
pub(super) const CLEANUP_SEARCH_AFTER: &str = "DELETE FROM code_repository_search
     WHERE rowid IN (
         SELECT search_rowid FROM code_repository_search_metadata
         WHERE source_scope = ?1 AND document_kind = 'reference'
           AND record_id > ?2 AND record_id <= ?3
     )";
pub(super) const CLEANUP_METADATA_FIRST: &str = "DELETE FROM code_repository_search_metadata
     WHERE source_scope = ?1 AND document_kind = 'reference' AND record_id <= ?2";
pub(super) const CLEANUP_METADATA_AFTER: &str = "DELETE FROM code_repository_search_metadata
     WHERE source_scope = ?1 AND document_kind = 'reference'
       AND record_id > ?2 AND record_id <= ?3";

// Each path has a single language in this frozen scope. Join it once per
// group, after aggregating the admitted page. The first page requires a
// clean owner set, so an unexpected pre-existing group fails the insert.
pub(super) const DISCOVERY_UPSERT_FIRST: &str =
    "INSERT INTO code_repository_reference_search_groups (
         source_scope, group_id, name, kind, path, target_hint, language_id, occurrence_count
     )
     SELECT ?1, grouped.group_id, grouped.name, grouped.kind, grouped.path,
            grouped.hint, coalesce(file.language_id, ''), grouped.occurrences
     FROM (
         SELECT min(reference_id) AS group_id, name, kind, path,
                coalesce(target_hint, '') AS hint, count(*) AS occurrences
         FROM code_repository_references
         WHERE source_scope = ?1 AND reference_id <= ?2
         GROUP BY name, kind, path, coalesce(target_hint, '')
     ) grouped
     LEFT JOIN code_repository_files file
       ON file.source_scope = ?1 AND file.path = grouped.path
     RETURNING 1";

// A previous page already owns the minimum ID. Reassigning group_id even
// to itself rewrites both its primary and path indexes. Reject an owner
// ahead of the cursor via the NOT NULL count constraint. WHERE 1 separates
// the JOIN from SQLite's UPSERT clause. Return one bit per affected group.
pub(super) const DISCOVERY_UPSERT_AFTER: &str =
    "INSERT INTO code_repository_reference_search_groups (
         source_scope, group_id, name, kind, path, target_hint, language_id, occurrence_count
     )
     SELECT ?1, grouped.group_id, grouped.name, grouped.kind, grouped.path,
            grouped.hint, coalesce(file.language_id, ''), grouped.occurrences
     FROM (
         SELECT min(reference_id) AS group_id, name, kind, path,
                coalesce(target_hint, '') AS hint, count(*) AS occurrences
         FROM code_repository_references
         WHERE source_scope = ?1 AND reference_id > ?2 AND reference_id <= ?3
         GROUP BY name, kind, path, coalesce(target_hint, '')
     ) grouped
     LEFT JOIN code_repository_files file
       ON file.source_scope = ?1 AND file.path = grouped.path
     WHERE 1
     ON CONFLICT (source_scope, name, kind, path, target_hint) DO UPDATE SET
         occurrence_count = CASE WHEN group_id <= ?2
                                 THEN occurrence_count + excluded.occurrence_count END
     RETURNING group_id > ?2";

pub(super) const BUILD_INSERT_SEARCH_FIRST: &str = "INSERT INTO code_repository_search (
         source_scope, document_kind, record_id, path, language_id, content
     )
     SELECT source_scope, 'reference', group_id, path, language_id,
            CASE WHEN trim(name) = '' THEN '' ELSE name END
            || CASE WHEN trim(kind) = '' THEN ''
                    WHEN trim(name) = '' THEN kind ELSE ' ' || kind END
            || CASE WHEN trim(target_hint) = '' THEN ''
                    WHEN trim(name) = '' AND trim(kind) = '' THEN target_hint
                    ELSE ' ' || target_hint END
            || CASE WHEN trim(path) = '' THEN ''
                    WHEN trim(name) = '' AND trim(kind) = ''
                     AND trim(target_hint) = '' THEN path
                    ELSE ' ' || path END
     FROM code_repository_reference_search_groups
     WHERE source_scope = ?1 AND group_id <= ?2 ORDER BY group_id";
pub(super) const BUILD_INSERT_SEARCH_AFTER: &str = "INSERT INTO code_repository_search (
         source_scope, document_kind, record_id, path, language_id, content
     )
     SELECT source_scope, 'reference', group_id, path, language_id,
            CASE WHEN trim(name) = '' THEN '' ELSE name END
            || CASE WHEN trim(kind) = '' THEN ''
                    WHEN trim(name) = '' THEN kind ELSE ' ' || kind END
            || CASE WHEN trim(target_hint) = '' THEN ''
                    WHEN trim(name) = '' AND trim(kind) = '' THEN target_hint
                    ELSE ' ' || target_hint END
            || CASE WHEN trim(path) = '' THEN ''
                    WHEN trim(name) = '' AND trim(kind) = ''
                     AND trim(target_hint) = '' THEN path
                    ELSE ' ' || path END
     FROM code_repository_reference_search_groups
     WHERE source_scope = ?1 AND group_id > ?2 AND group_id <= ?3 ORDER BY group_id";
pub(super) const BUILD_INTERVAL_COUNT: &str = "SELECT COUNT(*)
     FROM code_repository_search
     WHERE rowid > ?1 AND rowid <= ?2";
pub(super) const BUILD_INSERT_METADATA: &str = "INSERT INTO code_repository_search_metadata (
         source_scope, document_kind, record_id, path, search_rowid
     )
     SELECT source_scope, document_kind, record_id, path, rowid
     FROM code_repository_search
     WHERE rowid > ?1 AND rowid <= ?2 AND source_scope = ?3";

// The scope proof guarantees local rowids but admission still checks every
// position and charges the same payload, language and cursor as a key page.
pub(super) const DISCOVERY_SCAN_ROWS: &str = "SELECT reference.rowid,
         octet_length(reference.reference_id),
         octet_length(reference.source_scope) + octet_length(reference.reference_id)
         + octet_length(reference.name) + octet_length(reference.kind)
         + octet_length(reference.path) + coalesce(octet_length(reference.target_hint), 0)
         + coalesce(octet_length(file.language_id), 0) + 81
     FROM code_repository_references reference NOT INDEXED
     LEFT JOIN code_repository_files file
       ON file.source_scope = reference.source_scope AND file.path = reference.path
     WHERE reference.source_scope = ?1 AND reference.rowid BETWEEN ?2 AND ?3
     ORDER BY reference.rowid";

// Physical pages can lower a group's canonical minimum. Only merge with
// an owner from an earlier admitted page of this exact equivalence class.
// A collision with any other owner violates the NOT NULL count constraint.
pub(super) const DISCOVERY_UPSERT_ROWS: &str =
    "INSERT INTO code_repository_reference_search_groups (
         source_scope, group_id, name, kind, path, target_hint, language_id, occurrence_count
     )
     SELECT ?1, grouped.group_id, grouped.name, grouped.kind, grouped.path,
            grouped.hint, coalesce(file.language_id, ''), grouped.occurrences
     FROM (
         SELECT min(reference_id) AS group_id, name, kind, path,
                coalesce(target_hint, '') AS hint, count(*) AS occurrences
         FROM code_repository_references NOT INDEXED
         WHERE source_scope = ?1 AND rowid BETWEEN ?2 AND ?3
         GROUP BY path, name, kind, coalesce(target_hint, '')
     ) grouped
     LEFT JOIN code_repository_files file
       ON file.source_scope = ?1 AND file.path = grouped.path
     WHERE 1
     ON CONFLICT (source_scope, name, kind, path, target_hint) DO UPDATE SET
         group_id = min(group_id, excluded.group_id),
         occurrence_count = CASE WHEN EXISTS (
             SELECT 1 FROM code_repository_references earlier
             WHERE earlier.source_scope = ?1
               AND earlier.reference_id = code_repository_reference_search_groups.group_id
               AND earlier.rowid >= ?4 AND earlier.rowid < ?2
               AND earlier.name = excluded.name AND earlier.kind = excluded.kind
               AND earlier.path = excluded.path AND coalesce(earlier.target_hint, '') = excluded.target_hint
         ) THEN occurrence_count + excluded.occurrence_count END
     RETURNING rowid > ?5";

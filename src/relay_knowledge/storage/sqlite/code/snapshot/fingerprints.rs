use rusqlite::{Connection, params, params_from_iter, types::Value};

use crate::{domain::CodeFileFingerprint, storage::StorageError};

pub(in crate::storage::sqlite::code) fn indexed_paths(
    connection: &Connection,
    source_scope: &str,
    paths: &[String],
) -> Result<Vec<String>, StorageError> {
    if paths.len() > crate::domain::MAX_REQUIRED_PATHS {
        return Err(StorageError::InvalidInput(
            "indexed path check exceeds the path limit".into(),
        ));
    }
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let placeholders = std::iter::repeat_n("?", paths.len())
        .collect::<Vec<_>>()
        .join(",");
    let sql = format!(
        "SELECT path FROM code_repository_files WHERE source_scope = ? AND path IN ({placeholders})
         AND parse_status IN ('parsed', 'text_only', 'partial') ORDER BY path"
    );
    let mut statement = connection.prepare(&sql)?;
    let values = std::iter::once(source_scope).chain(paths.iter().map(String::as_str));
    let rows = statement.query_map(params_from_iter(values), |row| row.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(in crate::storage::sqlite::code) fn file_fingerprints(
    connection: &mut Connection,
    repository_id: &str,
) -> Result<Vec<CodeFileFingerprint>, StorageError> {
    let mut statement = connection.prepare(
        "
        SELECT path, blob_hash
        FROM code_repository_files
        WHERE repository_id = ?1
          AND source_scope = (
              SELECT last_indexed_scope_id FROM code_repositories WHERE repository_id = ?1
          )
        ORDER BY path ASC
        ",
    )?;
    let rows = statement.query_map(params![repository_id], |row| {
        Ok(CodeFileFingerprint {
            path: row.get(0)?,
            blob_hash: row.get(1)?,
        })
    })?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StorageError::from)
}

pub(in crate::storage::sqlite::code) fn file_fingerprints_for_scope(
    connection: &mut Connection,
    source_scope: &str,
) -> Result<Vec<CodeFileFingerprint>, StorageError> {
    let mut statement = connection.prepare(
        "
        SELECT path, blob_hash
        FROM code_repository_files
        WHERE source_scope = ?1
        ORDER BY path ASC
        ",
    )?;
    let rows = statement.query_map(params![source_scope], |row| {
        Ok(CodeFileFingerprint {
            path: row.get(0)?,
            blob_hash: row.get(1)?,
        })
    })?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StorageError::from)
}

pub(in crate::storage::sqlite::code) fn file_fingerprints_for_paths(
    connection: &mut Connection,
    source_scope: &str,
    paths: &[String],
) -> Result<Vec<CodeFileFingerprint>, StorageError> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let placeholders = std::iter::repeat_n("?", paths.len())
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "
        SELECT path, blob_hash
        FROM code_repository_files
        WHERE source_scope = ?
          AND path IN ({placeholders})
        ORDER BY path ASC
        "
    );
    let mut values = vec![Value::Text(source_scope.to_owned())];
    values.extend(paths.iter().cloned().map(Value::Text));
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map(params_from_iter(values), |row| {
        Ok(CodeFileFingerprint {
            path: row.get(0)?,
            blob_hash: row.get(1)?,
        })
    })?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StorageError::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_path_checks_exclude_failed_files_and_never_cross_scopes() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE code_repository_files(
                source_scope TEXT, path TEXT, parse_status TEXT, PRIMARY KEY(source_scope, path)
             );
             INSERT INTO code_repository_files VALUES
              ('old','lib.rs','parsed'), ('new','lib.rs','failed'),
              ('new','generated.rs','excluded'), ('new','test.rs','partial'),
              ('new','notes.md','text_only'), ('new','util.rs','parsed'),
              ('new','path/other','parsed'), ('new','like%.rs','parsed');",
            )
            .unwrap();
        let paths = [
            "lib.rs",
            "generated.rs",
            "test.rs",
            "util.rs",
            "notes.md",
            "path",
            "like%.rs",
            "Like%.rs",
        ]
        .map(String::from);
        assert_eq!(
            indexed_paths(&connection, "new", &paths).unwrap(),
            ["like%.rs", "notes.md", "test.rs", "util.rs"]
        );
        assert_eq!(
            indexed_paths(&connection, "old", &paths).unwrap(),
            ["lib.rs"]
        );
        assert!(indexed_paths(&connection, "new", &[]).unwrap().is_empty());
        let excess = vec![String::new(); crate::domain::MAX_REQUIRED_PATHS + 1];
        assert!(indexed_paths(&connection, "new", &excess).is_err());
    }
}

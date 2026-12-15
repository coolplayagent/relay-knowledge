use super::*;

#[test]
fn topic_row_mapping_preserves_source_range_and_version() {
    let connection = Connection::open_in_memory().expect("database should open");

    let topic = connection
        .query_row(
            "
            SELECT 'topic', 'repository', 'scope', 'Architecture',
                   'document_heading', 'docs/architecture.md', 4, 8, 9
            ",
            [],
            topic_from_row,
        )
        .expect("software topic should decode");

    assert_eq!(topic.topic_id, "topic");
    assert_eq!(topic.source_path, "docs/architecture.md");
    assert_eq!(topic.line_range, RepositoryCodeRange { start: 4, end: 8 });
    assert_eq!(topic.created_graph_version, GraphVersion::new(9));
}

fn projection_database() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch(
            "
            CREATE TABLE code_repository_symbols (
                repository_id TEXT NOT NULL,
                source_scope TEXT NOT NULL,
                path TEXT NOT NULL,
                name TEXT NOT NULL,
                kind TEXT NOT NULL,
                line_start INTEGER NOT NULL,
                line_end INTEGER NOT NULL,
                language_id TEXT NOT NULL DEFAULT 'yaml'
            );
            CREATE INDEX by_file ON code_repository_symbols(source_scope, path, line_end, line_start);
            CREATE TABLE software_topics (
                topic_id TEXT PRIMARY KEY,
                repository_id TEXT NOT NULL,
                source_scope TEXT NOT NULL,
                name TEXT NOT NULL,
                topic_kind TEXT NOT NULL,
                source_path TEXT NOT NULL,
                line_start INTEGER NOT NULL,
                line_end INTEGER NOT NULL,
                created_graph_version INTEGER NOT NULL
            );
            ",
        )
        .unwrap();
    connection
}

fn projected_map_topic(connection: &Connection, version: u64) -> SoftwareTopic {
    let count = materialize_topics(connection, "scope", GraphVersion::new(version)).unwrap();
    assert_eq!(count, 1);
    connection
        .query_row(
            "SELECT * FROM software_topics WHERE source_scope = 'scope' AND topic_kind = 'knowledge_map_topic'",
            [],
            topic_from_row,
        )
        .unwrap()
}

#[test]
fn knowledge_map_projection_reads_only_the_owned_contract_path() {
    let connection = projection_database();
    connection
        .execute(
            "
            INSERT INTO code_repository_symbols
                (repository_id, source_scope, path, name, kind, line_start, line_end)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ",
            params![
                "repository",
                "scope",
                KNOWLEDGE_MAP_RELATIVE_PATH,
                "Storage",
                "knowledge_map_topic",
                2_u64,
                5_u64,
            ],
        )
        .expect("topic should seed");

    let topic = projected_map_topic(&connection, 4);
    assert_eq!(topic.name, "Storage");
    assert_eq!(topic.created_graph_version, GraphVersion::new(4));
}

#[test]
fn knowledge_map_projection_uses_only_root_authorized_v2_shards() {
    let connection = projection_database();
    connection
        .execute_batch(
            "
            INSERT INTO code_repository_symbols
                (repository_id, source_scope, path, name, kind, line_start, line_end)
            VALUES
                ('repository', 'scope', '.knowledge/knowledge-map.yaml',
                 '.knowledge/topics/current.yaml', 'knowledge_map_topic_shard_ref', 5, 5),
                ('repository', 'scope', '.knowledge/knowledge-map.yaml',
                 'Build', 'knowledge_map_topic_shard_topic', 5, 5),
                ('repository', 'scope', '.knowledge/knowledge-map.yaml',
                 'matching-identity', 'knowledge_map_topic_shard_identity', 5, 5),
                ('repository', 'scope', '.knowledge/topics/current.yaml',
                 'Build', 'knowledge_map_topic_shard', 3, 3),
                ('repository', 'scope', '.knowledge/topics/current.yaml',
                 'matching-identity', 'knowledge_map_topic_shard_identity', 3, 3),
                ('repository', 'scope', '.knowledge/knowledge-map.yaml',
                 '.knowledge/topics/mismatch.yaml', 'knowledge_map_topic_shard_ref', 6, 6),
                ('repository', 'scope', '.knowledge/knowledge-map.yaml',
                 'Mismatch', 'knowledge_map_topic_shard_topic', 6, 6),
                ('repository', 'scope', '.knowledge/knowledge-map.yaml',
                 'root-identity', 'knowledge_map_topic_shard_identity', 6, 6),
                ('repository', 'scope', '.knowledge/topics/mismatch.yaml',
                 'Mismatch', 'knowledge_map_topic_shard', 3, 3),
                ('repository', 'scope', '.knowledge/topics/mismatch.yaml',
                 'different-shard-identity', 'knowledge_map_topic_shard_identity', 3, 3),
                ('repository', 'scope', '.knowledge/topics/orphan.yaml',
                 'Orphan', 'knowledge_map_topic_shard', 3, 3);
            ",
        )
        .expect("v2 topic source schema should initialize");

    let topic = projected_map_topic(&connection, 5);
    assert_eq!(topic.name, "Build");
    assert_eq!(topic.source_path, ".knowledge/topics/current.yaml");
}

#[test]
fn code_index_persistence_performance_suite_topics_stream_rows_and_prepare_once() {
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    let project = |size: usize| {
        let connection = projection_database();
        connection
            .execute(
                "WITH RECURSIVE lines(n) AS (
                 VALUES(1) UNION ALL SELECT n + 1 FROM lines WHERE n < ?1
             ) INSERT INTO code_repository_symbols
             SELECT 'repo', 'scope', 'a.md', 'Repeated', 'heading', n, n + 1, 'markdown'
             FROM lines",
                [size],
            )
            .unwrap();
        connection
            .execute_batch(
                "INSERT INTO code_repository_symbols VALUES
             ('repo', 'other', 'a.md', 'Unrelated', 'heading', 1, 2, 'markdown'),
             ('repo', 'scope', 'a.md', 'Ignored', 'heading', 1, 2, 'rust'),
             ('repo', 'scope', 'a.md', 'Ignored', 'field', 1, 2, 'markdown'),
             ('repo', 'scope', 'b.md', 'Distinct', 'heading', 1, 2, 'markdown'),
             ('repo', 'scope', 'a.md', 'Distinct', 'heading', 1, 2, 'markdown'),
             ('repo', 'scope', 'a.md', 'Repeated', 'heading', 1, 2, 'markdown');",
            )
            .unwrap();
        let prepares = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&prepares);
        connection.authorizer(Some(move |context: AuthContext<'_>| {
            if matches!(
                context.action,
                AuthAction::Insert {
                    table_name: "software_topics"
                }
            ) {
                seen.fetch_add(1, Ordering::Relaxed);
            }
            Authorization::Allow
        }));
        let samples = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&samples);
        connection.progress_handler(
            100,
            Some(move || {
                counted.fetch_add(1, Ordering::Relaxed);
                false
            }),
        );
        let count = materialize_topics(&connection, "scope", GraphVersion::new(7)).unwrap();
        connection.progress_handler(0, None::<fn() -> bool>);
        assert_eq!(prepares.load(Ordering::Relaxed), 1);
        assert_eq!(count, size + 2);
        let topic = connection
            .query_row(
                "SELECT * FROM software_topics WHERE name = 'Repeated' AND line_start = ?1",
                [size],
                topic_from_row,
            )
            .unwrap();
        assert_eq!(topic.topic_kind, "document_heading");
        assert_eq!(topic.line_range.end, u32::try_from(size).unwrap() + 1);
        assert_eq!(topic.created_graph_version, GraphVersion::new(7));
        samples.load(Ordering::Relaxed)
    };

    let small = project(1_025);
    let large = project(8_193);
    assert!(
        small > 0 && large < small * 10,
        "SQLite samples {small} -> {large}"
    );
}

#[test]
fn invalid_heading_after_a_valid_row_rolls_back_the_projection() {
    let mut connection = projection_database();
    connection
        .execute_batch(
            "INSERT INTO code_repository_symbols VALUES
         ('repo', 'scope', 'a.md', 'First', 'heading', 1, 2, 'markdown'),
         ('repo', 'scope', 'b.md', '  ', 'heading', 3, 4, 'markdown');",
        )
        .unwrap();
    let transaction = connection.transaction().unwrap();
    let error = materialize_topics(&transaction, "scope", GraphVersion::new(7)).unwrap_err();
    assert!(matches!(error, StorageError::InvalidInput(_)));
    transaction.rollback().unwrap();
    assert_eq!(count_topics(&connection, "scope").unwrap(), 0);
}

#[test]
fn topic_queries_prioritize_specific_documents_before_root_overviews() {
    let connection = Connection::open_in_memory().expect("database should open");
    connection
        .execute_batch(
            "
            CREATE TABLE software_topics (
                topic_id TEXT PRIMARY KEY,
                repository_id TEXT NOT NULL,
                source_scope TEXT NOT NULL,
                name TEXT NOT NULL,
                topic_kind TEXT NOT NULL,
                source_path TEXT NOT NULL,
                line_start INTEGER NOT NULL,
                line_end INTEGER NOT NULL,
                created_graph_version INTEGER NOT NULL
            );
            CREATE TABLE software_files (
                source_scope TEXT NOT NULL,
                path TEXT NOT NULL,
                language_id TEXT NOT NULL
            );
            INSERT INTO software_files VALUES
                ('scope', 'README.md', 'markdown'),
                ('scope', 'docs/architecture.md', 'markdown'),
                ('scope', '.knowledge/knowledge-map.yaml', 'yaml');
            INSERT INTO software_topics VALUES
                ('root', 'repo', 'scope', 'Getting Started', 'document_heading',
                 'README.md', 1, 2, 1),
                ('architecture', 'repo', 'scope', 'Runtime Architecture', 'document_heading',
                 'docs/architecture.md', 1, 2, 1),
                ('knowledge', 'repo', 'scope', 'runtime', 'knowledge_map_topic',
                 '.knowledge/knowledge-map.yaml', 3, 3, 1);
            ",
        )
        .expect("topic rows should seed");
    let request = SoftwareGlobalRequest::new(
        crate::domain::CodeRepositorySelector::new("repo", "commit", Vec::new(), Vec::new())
            .expect("selector should validate"),
        crate::domain::SoftwareGlobalKind::Topics,
        crate::domain::FreshnessPolicy::AllowStale,
        10,
    )
    .expect("request should validate");

    let topics = topics_for_scope(&connection, "scope", &request, 10).expect("topics should load");

    assert_eq!(
        topics
            .iter()
            .map(|topic| topic.name.as_str())
            .collect::<Vec<_>>(),
        ["Runtime Architecture", "runtime", "Getting Started"]
    );
}

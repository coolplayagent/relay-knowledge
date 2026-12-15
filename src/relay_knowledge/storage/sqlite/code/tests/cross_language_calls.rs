//! Cross-owner call resolution scenarios spanning indexed languages.

use std::collections::BTreeSet;

use crate::{
    domain::{
        CodeIndexBatch, CodeIndexResourceBudget, CodeIndexSession, CodeParseStatus, CodeQueryKind,
        CodeRepositoryRegistration, CodeRepositorySelector, CodeRetrievalRequest, FreshnessPolicy,
        RepositoryCodeFileRecord, RepositoryCodeRange, RepositoryCodeReferenceRecord,
        RepositoryCodeSymbolRecord,
    },
    storage::{
        CodeIndexPublicationStore as _, CodeQueryReadStore as _, RepositoryCatalogStore as _,
        SqliteGraphStore,
    },
};

const SOURCE_SCOPE: &str = "code:test:cross-language-calls:commit:tree";

#[tokio::test]
async fn cross_language_call_queries_resolve_c_cpp_cgo_and_rust_ffi_targets() {
    let store = registered_store().await;
    let session = session_for_scope(5);
    store
        .begin_code_index_session(session.clone())
        .await
        .expect("session should begin");
    store
        .apply_code_index_batch(CodeIndexBatch {
            repository_id: "repo".to_owned(),
            source_scope: SOURCE_SCOPE.to_owned(),
            batch_index: 1,
            parsed_byte_count: 160,
            files: vec![
                file("header-file", "include/rk_bridge.h", "c"),
                file("c-file", "src/c_entry.c", "c"),
                file("cpp-file", "src/cpp_bridge.cpp", "cpp"),
                file("go-file", "bridge/go_bridge.go", "go"),
                file("rust-file", "crates/rust_bridge/src/lib.rs", "rust"),
            ],
            symbols: vec![
                symbol(
                    "header-rk-c-decode",
                    "header-file",
                    "include/rk_bridge.h",
                    "rk_c_decode",
                    "c",
                    "function_declaration",
                    range(1, 1),
                ),
                symbol(
                    "c-rk-c-decode",
                    "c-file",
                    "src/c_entry.c",
                    "rk_c_decode",
                    "c",
                    "function",
                    range(3, 5),
                ),
                symbol(
                    "c-rk-c-encode",
                    "c-file",
                    "src/c_entry.c",
                    "rk_c_encode",
                    "c",
                    "function",
                    range(6, 6),
                ),
                symbol(
                    "c-entry-process",
                    "c-file",
                    "src/c_entry.c",
                    "rk_c_entry_process",
                    "c",
                    "function",
                    range(7, 11),
                ),
                symbol(
                    "cpp-score",
                    "cpp-file",
                    "src/cpp_bridge.cpp",
                    "rk_cpp_score",
                    "cpp",
                    "function",
                    range(3, 7),
                ),
                symbol(
                    "go-bridge",
                    "go-file",
                    "bridge/go_bridge.go",
                    "RunCgoBridge",
                    "go",
                    "function",
                    range(8, 12),
                ),
                symbol(
                    "rust-bridge",
                    "rust-file",
                    "crates/rust_bridge/src/lib.rs",
                    "run_rust_bridge",
                    "rust",
                    "function",
                    range(8, 11),
                ),
                symbol(
                    "rust-ffi-declaration-a",
                    "rust-file",
                    "crates/rust_bridge/src/lib.rs",
                    "ffi::rk_c_decode",
                    "rust",
                    "function_declaration",
                    range(4, 4),
                ),
                symbol(
                    "rust-ffi-declaration-b",
                    "rust-file",
                    "crates/rust_bridge/src/lib.rs",
                    "ffi::rk_c_decode",
                    "rust",
                    "function_declaration",
                    range(5, 5),
                ),
                with_signature(
                    symbol(
                        "rust-ffi-encode-declaration",
                        "rust-file",
                        "crates/rust_bridge/src/lib.rs",
                        "ffi::rk_c_encode",
                        "rust",
                        "function",
                        range(6, 6),
                    ),
                    "fn rk_c_encode(input: *const u8);",
                ),
                symbol(
                    "c-connect",
                    "c-file",
                    "src/c_entry.c",
                    "connect",
                    "c",
                    "function",
                    range(13, 15),
                ),
                symbol(
                    "constant-not-callable",
                    "rust-file",
                    "crates/rust_bridge/src/lib.rs",
                    "not_callable_target",
                    "rust",
                    "constant",
                    range(16, 16),
                ),
                symbol(
                    "rust-ffi-scoped-constant",
                    "rust-file",
                    "crates/rust_bridge/src/lib.rs",
                    "ffi::scoped_constant",
                    "rust",
                    "constant",
                    range(17, 17),
                ),
            ],
            references: vec![
                reference(
                    "c-calls-cpp",
                    "c-file",
                    "src/c_entry.c",
                    "rk_cpp_score",
                    range(9, 9),
                ),
                reference(
                    "cpp-calls-c",
                    "cpp-file",
                    "src/cpp_bridge.cpp",
                    "rk_c_decode",
                    range(5, 5),
                ),
                reference(
                    "go-calls-c",
                    "go-file",
                    "bridge/go_bridge.go",
                    "C.rk_c_decode",
                    range(10, 10),
                ),
                reference(
                    "rust-calls-c",
                    "rust-file",
                    "crates/rust_bridge/src/lib.rs",
                    "ffi::rk_c_decode",
                    range(10, 10),
                ),
                reference(
                    "rust-calls-c-through-unique-scoped-declaration",
                    "rust-file",
                    "crates/rust_bridge/src/lib.rs",
                    "ffi::rk_c_encode",
                    range(11, 11),
                ),
                reference(
                    "rust-namespaced-connect",
                    "rust-file",
                    "crates/rust_bridge/src/lib.rs",
                    "module::connect",
                    range(12, 12),
                ),
                reference(
                    "rust-module-sys-connect",
                    "rust-file",
                    "crates/rust_bridge/src/lib.rs",
                    "module::sys::connect",
                    range(13, 13),
                ),
                reference(
                    "rust-client-ffi-connect",
                    "rust-file",
                    "crates/rust_bridge/src/lib.rs",
                    "client.ffi.connect",
                    range(14, 14),
                ),
                reference(
                    "rust-c-member-connect",
                    "rust-file",
                    "crates/rust_bridge/src/lib.rs",
                    "C.connect",
                    range(15, 15),
                ),
                reference(
                    "go-object-c-connect",
                    "go-file",
                    "bridge/go_bridge.go",
                    "obj.C.connect",
                    range(14, 14),
                ),
                reference(
                    "rust-ffi-non-callable",
                    "rust-file",
                    "crates/rust_bridge/src/lib.rs",
                    "ffi::not_callable_target",
                    range(18, 18),
                ),
                reference(
                    "rust-ffi-scoped-non-callable",
                    "rust-file",
                    "crates/rust_bridge/src/lib.rs",
                    "ffi::scoped_constant",
                    range(19, 19),
                ),
            ],
            imports: Vec::new(),
            dependencies: Vec::new(),
            feature_flags: Vec::new(),
            framework_nodes: Vec::new(),
            framework_edges: Vec::new(),
            routes: Vec::new(),
            chunks: Vec::new(),
            diagnostics: Vec::new(),
        })
        .await
        .expect("batch should persist");
    store
        .finalize_code_index_session(session)
        .await
        .expect("session should finalize");

    let c_callers = search(&store, "rk_c_decode", CodeQueryKind::Callers).await;
    let c_caller_paths = c_callers
        .iter()
        .map(|hit| hit.path.as_str())
        .collect::<BTreeSet<_>>();

    assert!(c_caller_paths.contains("src/cpp_bridge.cpp"));
    assert!(c_caller_paths.contains("bridge/go_bridge.go"));
    assert!(c_caller_paths.contains("crates/rust_bridge/src/lib.rs"));
    assert!(
        c_callers
            .iter()
            .all(|hit| hit.edge_resolution_state.as_deref() == Some("resolved"))
    );
    assert!(c_callers.iter().any(|hit| {
        hit.path == "src/cpp_bridge.cpp" && hit.edge_target_hint.as_deref() == Some("rk_c_decode")
    }));
    assert!(c_callers.iter().any(|hit| {
        hit.path == "bridge/go_bridge.go"
            && hit.edge_target_hint.as_deref() == Some("C.rk_c_decode")
    }));
    assert!(c_callers.iter().any(|hit| {
        hit.path == "crates/rust_bridge/src/lib.rs"
            && hit.edge_target_hint.as_deref() == Some("ffi::rk_c_decode")
    }));

    let scoped_rust_callers = search(&store, "ffi::rk_c_decode", CodeQueryKind::Callers).await;
    assert!(scoped_rust_callers.iter().any(|hit| {
        hit.path == "crates/rust_bridge/src/lib.rs"
            && hit.edge_target_hint.as_deref() == Some("ffi::rk_c_decode")
    }));

    let c_encode_callers = search(&store, "rk_c_encode", CodeQueryKind::Callers).await;
    assert!(c_encode_callers.iter().any(|hit| {
        hit.path == "crates/rust_bridge/src/lib.rs"
            && hit.edge_target_hint.as_deref() == Some("ffi::rk_c_encode")
    }));
    let unique_scoped_declaration =
        reference_resolution(&store, "rust-calls-c-through-unique-scoped-declaration").await;
    assert_eq!(unique_scoped_declaration.0, "resolved");
    assert_eq!(
        unique_scoped_declaration.1.as_deref(),
        Some("c-rk-c-encode")
    );
    assert_eq!(
        unique_scoped_declaration.2.as_deref(),
        Some("ffi::rk_c_encode")
    );

    let cpp_callers = search(&store, "rk_cpp_score", CodeQueryKind::Callers).await;
    assert_eq!(cpp_callers[0].path, "src/c_entry.c");
    assert_eq!(
        cpp_callers[0].edge_target_hint.as_deref(),
        Some("rk_cpp_score")
    );

    let c_entry_callees = search(&store, "rk_c_entry_process", CodeQueryKind::Callees).await;
    assert_eq!(c_entry_callees[0].path, "src/c_entry.c");
    assert!(c_entry_callees[0].excerpt.contains("rk_cpp_score"));

    let namespaced_connect = reference_resolution(&store, "rust-namespaced-connect").await;
    assert_eq!(namespaced_connect.0, "unresolved");
    assert_eq!(namespaced_connect.1, None);
    assert_eq!(namespaced_connect.2.as_deref(), Some("module::connect"));

    let module_sys_connect = reference_resolution(&store, "rust-module-sys-connect").await;
    assert_eq!(module_sys_connect.0, "unresolved");
    assert_eq!(module_sys_connect.1, None);
    assert_eq!(
        module_sys_connect.2.as_deref(),
        Some("module::sys::connect")
    );

    let client_ffi_connect = reference_resolution(&store, "rust-client-ffi-connect").await;
    assert_eq!(client_ffi_connect.0, "unresolved");
    assert_eq!(client_ffi_connect.1, None);
    assert_eq!(client_ffi_connect.2.as_deref(), Some("client.ffi.connect"));

    let rust_c_connect = reference_resolution(&store, "rust-c-member-connect").await;
    assert_eq!(rust_c_connect.0, "unresolved");
    assert_eq!(rust_c_connect.1, None);
    assert_eq!(rust_c_connect.2.as_deref(), Some("C.connect"));

    let go_object_c_connect = reference_resolution(&store, "go-object-c-connect").await;
    assert_eq!(go_object_c_connect.0, "unresolved");
    assert_eq!(go_object_c_connect.1, None);
    assert_eq!(go_object_c_connect.2.as_deref(), Some("obj.C.connect"));

    let non_callable = reference_resolution(&store, "rust-ffi-non-callable").await;
    assert_eq!(non_callable.0, "unresolved");
    assert_eq!(non_callable.1, None);
    assert_eq!(non_callable.2.as_deref(), Some("ffi::not_callable_target"));

    let scoped_non_callable = reference_resolution(&store, "rust-ffi-scoped-non-callable").await;
    assert_eq!(scoped_non_callable.0, "unresolved");
    assert_eq!(scoped_non_callable.1, None);
    assert_eq!(
        scoped_non_callable.2.as_deref(),
        Some("ffi::scoped_constant")
    );
}

#[tokio::test]
async fn finalize_reruns_call_target_checks_for_pre_resolved_calls() {
    let store = registered_store().await;
    let session = session_for_scope(1);
    let mut pre_resolved_non_callable = reference(
        "pre-resolved-non-callable",
        "rust-file",
        "src/lib.rs",
        "not_callable_target",
        range(3, 3),
    );
    pre_resolved_non_callable.target_symbol_snapshot_id = Some("constant-not-callable".to_owned());
    pre_resolved_non_callable.resolution_state = "resolved".to_owned();
    pre_resolved_non_callable.confidence_basis_points = 8_000;
    pre_resolved_non_callable.confidence_tier = "inferred".to_owned();

    store
        .begin_code_index_session(session.clone())
        .await
        .expect("session should begin");
    store
        .apply_code_index_batch(CodeIndexBatch {
            repository_id: "repo".to_owned(),
            source_scope: SOURCE_SCOPE.to_owned(),
            batch_index: 1,
            parsed_byte_count: 80,
            files: vec![file("rust-file", "src/lib.rs", "rust")],
            symbols: vec![symbol(
                "constant-not-callable",
                "rust-file",
                "src/lib.rs",
                "not_callable_target",
                "rust",
                "constant",
                range(1, 1),
            )],
            references: vec![pre_resolved_non_callable],
            imports: Vec::new(),
            dependencies: Vec::new(),
            feature_flags: Vec::new(),
            framework_nodes: Vec::new(),
            framework_edges: Vec::new(),
            routes: Vec::new(),
            chunks: Vec::new(),
            diagnostics: Vec::new(),
        })
        .await
        .expect("batch should persist");
    store
        .finalize_code_index_session(session)
        .await
        .expect("session should finalize");

    let resolution = reference_resolution(&store, "pre-resolved-non-callable").await;
    assert_eq!(resolution.0, "unresolved");
    assert_eq!(resolution.1, None);
    assert_eq!(resolution.2.as_deref(), Some("not_callable_target"));
}

async fn registered_store() -> SqliteGraphStore {
    let store = SqliteGraphStore::open_in_memory().expect("store should open");
    let registration =
        CodeRepositoryRegistration::new("repo", "fixture", "/tmp/repo", Vec::new(), Vec::new())
            .expect("registration should validate");
    store
        .upsert_code_repository(registration)
        .await
        .expect("repository should persist");

    store
}

fn session_for_scope(total_path_count: usize) -> CodeIndexSession {
    CodeIndexSession {
        repository_id: "repo".to_owned(),
        source_scope: SOURCE_SCOPE.to_owned(),
        base_resolved_commit_sha: None,
        resolved_commit_sha: "commit".to_owned(),
        tree_hash: "tree".to_owned(),
        path_filters: Vec::new(),
        language_filters: Vec::new(),
        full_replace: true,
        total_path_count,
        changed_path_count: total_path_count,
        skipped_unchanged_count: 0,
        deleted_paths: Vec::new(),
        changed_paths: Vec::new(),
        tombstones: Vec::new(),
        workspaces: Vec::new(),
        resource_budget: CodeIndexResourceBudget::new(1, 16 * 1024, 1024).expect("budget"),
    }
}

async fn search(
    store: &SqliteGraphStore,
    query: &str,
    kind: CodeQueryKind,
) -> Vec<crate::domain::CodeRetrievalHit> {
    let selector = CodeRepositorySelector::new("fixture", "commit", Vec::new(), Vec::new())
        .expect("selector should validate");
    store
        .search_code(
            CodeRetrievalRequest::new(query, selector, kind, 10, FreshnessPolicy::AllowStale)
                .expect("request should validate"),
        )
        .await
        .expect("query should succeed")
}

async fn reference_resolution(
    store: &SqliteGraphStore,
    reference_id: &str,
) -> (String, Option<String>, Option<String>) {
    let reference_id = reference_id.to_owned();
    store
        .run(move |connection| {
            connection
                .query_row(
                    "
                    SELECT resolution_state, target_symbol_snapshot_id, target_hint
                    FROM code_repository_references
                    WHERE source_scope = ?1 AND reference_id = ?2
                    ",
                    rusqlite::params![SOURCE_SCOPE, reference_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .map_err(crate::storage::StorageError::from)
        })
        .await
        .expect("reference resolution should load")
}

fn file(file_id: &str, path: &str, language_id: &str) -> RepositoryCodeFileRecord {
    RepositoryCodeFileRecord {
        okf_projection_v1: None,
        repository_id: "repo".to_owned(),
        source_scope: SOURCE_SCOPE.to_owned(),
        file_id: file_id.to_owned(),
        path: path.to_owned(),
        language_id: language_id.to_owned(),
        blob_hash: format!("{file_id}-hash"),
        byte_len: 80,
        line_count: 20,
        parse_status: CodeParseStatus::Parsed,
        is_generated: false,
        degraded_reason: None,
    }
}

fn symbol(
    symbol_snapshot_id: &str,
    file_id: &str,
    path: &str,
    name: &str,
    language_id: &str,
    kind: &str,
    line_range: RepositoryCodeRange,
) -> RepositoryCodeSymbolRecord {
    RepositoryCodeSymbolRecord {
        type_owner: None,
        repository_id: "repo".to_owned(),
        source_scope: SOURCE_SCOPE.to_owned(),
        symbol_snapshot_id: symbol_snapshot_id.to_owned(),
        canonical_symbol_id: format!("repo://repo/{}::{name}", path.replace('/', "::")),
        file_id: file_id.to_owned(),
        path: path.to_owned(),
        language_id: language_id.to_owned(),
        name: name.to_owned(),
        qualified_name: format!("{}::{name}", path.replace('/', "::")),
        kind: kind.to_owned(),
        signature: match (language_id, kind) {
            ("c", "function") => format!("int {name}(void) {{"),
            ("c", "function_declaration") => format!("int {name}(void);"),
            _ => format!("{kind} {name}"),
        },
        doc_comment: None,
        byte_range: range(0, 8),
        line_range,
        symbol_role: None,
    }
}

fn with_signature(
    mut record: RepositoryCodeSymbolRecord,
    signature: &str,
) -> RepositoryCodeSymbolRecord {
    record.signature = signature.to_owned();
    record
}

fn reference(
    reference_id: &str,
    file_id: &str,
    path: &str,
    name: &str,
    line_range: RepositoryCodeRange,
) -> RepositoryCodeReferenceRecord {
    RepositoryCodeReferenceRecord {
        repository_id: "repo".to_owned(),
        source_scope: SOURCE_SCOPE.to_owned(),
        reference_id: reference_id.to_owned(),
        file_id: file_id.to_owned(),
        path: path.to_owned(),
        name: name.to_owned(),
        kind: "call".to_owned(),
        target_symbol_snapshot_id: None,
        target_hint: Some(name.to_owned()),
        resolution_state: "unresolved".to_owned(),
        confidence_basis_points: 2_500,
        confidence_tier: "ambiguous".to_owned(),
        byte_range: range(0, 8),
        line_range,
    }
}

fn range(start: u32, end: u32) -> RepositoryCodeRange {
    RepositoryCodeRange { start, end }
}

#[tokio::test]
async fn code_index_persistence_performance_suite_rust_qualified_calls_keep_owners_after_publish() {
    let mut source = String::from(
        "struct Engine;\nimpl Engine { fn start() {} fn reset() { Self::start(); } }\n\
         fn local() { Engine::start(); }\nfn external() {\n",
    );
    for i in 0..96 {
        source.push_str(&format!("    Remote{i}::start();\n"));
    }
    source.push_str("}\n");
    let snapshot = crate::code::syntax_snapshot_for_tests(&[("src/lib.rs", &source)]);
    let expected = snapshot
        .symbols
        .iter()
        .find(|s| s.name == "start")
        .unwrap()
        .symbol_snapshot_id
        .clone();
    let (store, session) = publish_syntax_snapshot(snapshot, source.len()).await;
    let rows = store
        .run(move |connection| {
            let mut statement = connection.prepare(
                "SELECT target_hint, target_symbol_snapshot_id, resolution_state, confidence_tier
             FROM code_repository_references
             WHERE source_scope = ?1 AND kind = 'call' AND name = 'start'
             ORDER BY byte_start",
            )?;
            let rows = statement
                .query_map([session.source_scope], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .await
        .unwrap();
    assert_eq!(rows.len(), 98);
    for (i, (hint, id, state, tier)) in rows.into_iter().enumerate() {
        if i < 2 {
            assert_eq!(hint, ["Self::start", "Engine::start"][i]);
            assert_eq!(id.as_ref(), Some(&expected));
            assert_eq!((state.as_str(), tier.as_str()), ("resolved", "exact"));
        } else {
            assert_eq!(hint, format!("Remote{}::start", i - 2));
            assert!(id.is_none());
            assert_eq!((state.as_str(), tier.as_str()), ("unresolved", "extracted"));
        }
    }
}

async fn publish_syntax_snapshot(
    snapshot: crate::domain::CodeIndexSnapshot,
    parsed_byte_count: usize,
) -> (SqliteGraphStore, CodeIndexSession) {
    let store = registered_store().await;
    let file_count = snapshot.files.len();
    let mut session = session_for_scope(file_count);
    session.resource_budget = CodeIndexResourceBudget::new(file_count, 128 * 1024, 1_024).unwrap();
    session.source_scope.clone_from(&snapshot.source_scope);
    store
        .begin_code_index_session(session.clone())
        .await
        .unwrap();
    store
        .apply_code_index_batch(CodeIndexBatch {
            repository_id: snapshot.repository_id,
            source_scope: snapshot.source_scope,
            batch_index: 1,
            parsed_byte_count,
            files: snapshot.files,
            symbols: snapshot.symbols,
            references: snapshot.references,
            imports: snapshot.imports,
            dependencies: snapshot.dependencies,
            feature_flags: snapshot.feature_flags,
            framework_nodes: snapshot.framework_nodes,
            framework_edges: snapshot.framework_edges,
            routes: snapshot.routes,
            chunks: snapshot.chunks,
            diagnostics: snapshot.diagnostics,
        })
        .await
        .unwrap();
    store
        .finalize_code_index_session(session.clone())
        .await
        .unwrap();
    (store, session)
}

#[tokio::test]
async fn code_index_persistence_performance_suite_same_line_calls_keep_distinct_selector_bytes() {
    let mut php = String::from("<?php\r\n// 数值\r\nfunction step_php($x) { return $x; }\r\n");
    let mut ruby = String::from("# 数值\r\ndef step_ruby(x)\r\n  x\r\nend\r\n");
    let mut swift = String::from("// 数值\r\nfunc step_swift(_ x: Int) -> Int { return x }\r\n");
    for i in 0..16 {
        php.push_str(&format!(
            "function sum_php{i}($x) {{ return step_php($x) + step_php(2); }}\r\n"
        ));
        ruby.push_str(&format!(
            "def sum_ruby{i}(x)\r\n  step_ruby(x) + step_ruby(2)\r\nend\r\n"
        ));
        swift.push_str(&format!(
            "func sum_swift{i}(_ x: Int) -> Int {{ return step_swift(x) + step_swift(2) }}\r\n"
        ));
    }
    let fixtures = [
        ("src/数值/Scale.php", php.as_str(), "step_php"),
        ("src/数值/Scale.rb", ruby.as_str(), "step_ruby"),
        ("src/数值/Scale.swift", swift.as_str(), "step_swift"),
    ];
    let sources = fixtures.map(|(path, source, _)| (path, source));
    let snapshot = crate::code::syntax_snapshot_for_tests(&sources);
    let (store, session) = publish_syntax_snapshot(
        snapshot,
        sources.iter().map(|(_, source)| source.len()).sum(),
    )
    .await;
    let rows = store
        .run(move |connection| {
            let mut statement = connection.prepare(
                "SELECT path, name, byte_start, byte_end FROM code_repository_references
             WHERE source_scope = ?1 AND kind = 'call' ORDER BY path, byte_start",
            )?;
            let rows = statement
                .query_map([session.source_scope], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, usize>(2)?,
                        row.get::<_, usize>(3)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .await
        .unwrap();
    let expected = fixtures
        .into_iter()
        .flat_map(|(path, source, name)| {
            // The first occurrence is the definition.
            source.match_indices(name).skip(1).map(move |(start, _)| {
                (path.to_owned(), name.to_owned(), start, start + name.len())
            })
        })
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 96);
    assert_eq!(rows, expected);
    for (path, source, name) in fixtures {
        let caller = name.replace("step", "sum") + "0";
        let hits = search(&store, &caller, CodeQueryKind::Callees).await;
        let mut starts = hits
            .iter()
            .filter(|hit| hit.edge_target_hint.as_deref() == Some(name))
            .map(|hit| hit.byte_range.start as usize)
            .collect::<Vec<_>>();
        starts.sort_unstable();
        let expected = source
            .match_indices(name)
            .skip(1)
            .take(2)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        assert_eq!(starts, expected, "{path}");
    }
}

#[tokio::test]
async fn code_index_persistence_performance_suite_exact_call_names_outweigh_fts_fragments() {
    let exact = "fn send() {}\nfn emit() { send(); }\nfn pump() { emit(); }\n";
    let mut broad = String::from(
        "fn queue(emit: usize) -> usize { emit + 1 }\n\
         fn emit_many(n: usize) -> usize { queue(n) }\n",
    );
    for i in 0..16 {
        broad.push_str(&format!(
            "fn emit_batch{i}(n: usize) -> usize {{ emit_many(n) + emit_many(n) }}\n"
        ));
    }
    let snapshot = crate::code::syntax_snapshot_for_tests(&[
        ("src/core_tests.rs", exact),
        ("src/emit.rs", &broad),
    ]);
    let (store, _) = publish_syntax_snapshot(snapshot, exact.len() + broad.len()).await;
    for (kind, target, line) in [
        (CodeQueryKind::Callers, "emit", 3),
        (CodeQueryKind::Callees, "send", 2),
    ] {
        let results = search(&store, "emit", kind).await;
        let first = &results[0];
        assert_eq!(first.path, "src/core_tests.rs", "{kind:?}");
        assert_eq!(first.edge_target_hint.as_deref(), Some(target));
        assert_eq!(first.line_range.start, line);
        assert!(results.iter().any(|hit| hit.path == "src/emit.rs"));

        // Filtering away the only exact endpoint must restore broad scoring.
        let filtered = search(&store, "path:src/emit.rs emit", kind).await;
        assert!(!filtered.is_empty());
        assert!(filtered.iter().all(|hit| hit.path == "src/emit.rs"));
        assert!(filtered[0].score > results[1].score);
    }
}

#[tokio::test]
async fn code_index_persistence_performance_suite_bounded_callees_keep_a_binding_in_the_same_caller()
 {
    let source = "fn flush_ready() {}\nfn transfer_packets() {\n\
                  QueueFactory::open();\nBufferPool::acquire();\nCodec::decode();\n\
                  MessageBus::send();\nSystemClock::now();\nflush_ready();\n}\n";
    let path = "src/packet.rs";
    let snapshot = crate::code::syntax_snapshot_for_tests(&[(path, source)]);
    let (store, _) = publish_syntax_snapshot(snapshot, source.len()).await;
    let selector = CodeRepositorySelector::new("fixture", "commit", vec![], vec![]).unwrap();
    for query in [
        "transfer_packets",
        "path:src/packet.rs transfer_packets",
        "lang:rust transfer_packets",
    ] {
        let wide = search(&store, query, CodeQueryKind::Callees).await;
        assert_eq!(wide.len(), 6);
        assert!(wide[..5].iter().all(|h| {
            h.edge_resolution_state.as_deref() == Some("unresolved")
                && h.symbol_snapshot_id.is_none()
                && h.score > wide[5].score
        }));
        let bound = &wide[5];
        assert_eq!(bound.edge_target_hint.as_deref(), Some("flush_ready"));
        assert_eq!(bound.edge_resolution_state.as_deref(), Some("resolved"));
        assert!(bound.symbol_snapshot_id.is_some());
        assert_eq!(bound.path, path);
        assert_eq!(
            &source[bound.byte_range.start as usize..bound.byte_range.end as usize],
            "flush_ready"
        );
        for limit in 1..=6 {
            let request = CodeRetrievalRequest::new(
                query,
                selector.clone(),
                CodeQueryKind::Callees,
                limit,
                FreshnessPolicy::AllowStale,
            )
            .unwrap();
            let narrow = store.search_code(request).await.unwrap();
            assert_eq!(narrow.len(), limit);
            let kept = if limit == 1 { 1 } else { limit - 1 };
            assert_eq!(narrow[..kept], wide[..kept]);
            if limit > 1 {
                assert_eq!(narrow.last(), Some(bound), "{query} at {limit}");
            }
        }
    }
}

#[tokio::test]
async fn code_index_persistence_performance_suite_rust_macros_never_bind_value_calls() {
    let mut source =
        String::from("macro_rules! send { () => { true } }\nfn send() {}\nfn dispatch() {\n");
    for _ in 0..32 {
        source.push_str("send!(); send(); foreign::send!(); measure!(); other();\n");
    }
    source.push_str("}\n");
    let other = "fn measure() {}\nmacro_rules! other { () => { true } }\n";
    let snapshot = crate::code::syntax_snapshot_for_tests(&[
        ("src/lib.rs", source.as_str()),
        ("src/other.rs", other),
    ]);
    let id = |kind: &str| {
        snapshot
            .symbols
            .iter()
            .find(|s| s.name == "send" && s.kind == kind)
            .unwrap()
            .symbol_snapshot_id
            .clone()
    };
    let function = id("function");
    let bang = id("macro");
    let expected = snapshot
        .references
        .iter()
        .filter(|r| r.kind == "call")
        .count();
    assert_eq!(expected, 160);
    let (store, session) = publish_syntax_snapshot(snapshot, source.len() + other.len()).await;
    let rows = store.run(move |connection| {
        let mut statement = connection.prepare(
            "SELECT c.target_hint, c.callee_symbol_snapshot_id, c.resolution_state, c.confidence_tier,
                    c.byte_start, c.byte_end
             FROM code_repository_calls c JOIN code_repository_references r
               ON c.source_scope=r.source_scope AND c.file_id=r.file_id AND r.kind='call'
              AND c.byte_start=r.byte_start AND c.byte_end=r.byte_end
              AND c.callee_symbol_snapshot_id IS r.target_symbol_snapshot_id
              AND c.target_hint=r.target_hint AND c.resolution_state=r.resolution_state
             WHERE c.source_scope=?1 ORDER BY c.byte_start",
        )?;
        let rows = statement.query_map([session.source_scope], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, String>(2)?,
                r.get::<_, String>(3)?, r.get::<_, usize>(4)?, r.get::<_, usize>(5)?))
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }).await.unwrap();
    assert_eq!(rows.len(), expected);
    for (index, (hint, target, state, tier, start, end)) in rows.into_iter().enumerate() {
        let (name, id, expected_tier) = match index % 5 {
            0 => ("send!", Some(&bang), "exact"),
            1 => ("send", Some(&function), "inferred"),
            2 => ("foreign::send!", None, "extracted"),
            3 => ("measure!", None, "extracted"),
            _ => ("other", None, "ambiguous"),
        };
        assert_eq!(hint, name);
        assert_eq!(target.as_ref(), id);
        assert_eq!(
            state,
            if id.is_some() {
                "resolved"
            } else {
                "unresolved"
            }
        );
        assert_eq!(tier, expected_tier);
        assert_eq!(
            &source[start..end],
            name.trim_start_matches("foreign::").trim_end_matches('!')
        );
    }
}

#[tokio::test]
async fn code_index_persistence_performance_suite_python_publishes_one_edge_per_named_call() {
    let mut source = String::from("def push(): pass\r\ndef process(client, callbacks):\r\n");
    for _ in 0..32 {
        source.push_str("    client.push().push(); callbacks[pick()](); build()()\r\n");
    }
    source.push_str("    type(client).seen = True\r\n");
    let snapshot = crate::code::syntax_snapshot_for_tests(&[("src/任务.py", &source)]);
    let (store, session) = publish_syntax_snapshot(snapshot, source.len()).await;
    let rows = store
        .run(move |connection| {
            let mut statement = connection.prepare(
                "SELECT c.callee_name, c.byte_start, c.byte_end, c.target_hint, c.resolution_state
             FROM code_repository_calls c JOIN code_repository_references r
               ON c.source_scope=r.source_scope AND c.file_id=r.file_id
              AND c.byte_start=r.byte_start AND c.byte_end=r.byte_end AND r.kind='call'
              AND c.target_hint=r.target_hint AND c.resolution_state=r.resolution_state
              AND c.line_start=r.line_start AND c.line_end=r.line_end
             WHERE c.source_scope=?1 ORDER BY c.byte_start",
            )?;
            let rows = statement
                .query_map([session.source_scope], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, usize>(1)?,
                        r.get::<_, usize>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .await
        .unwrap();
    assert_eq!(rows.len(), 129);
    for (i, (name, start, end, hint, state)) in rows.into_iter().enumerate() {
        let expected = if i == 128 {
            "type"
        } else {
            ["push", "push", "pick", "build"][i % 4]
        };
        assert_eq!(name, expected);
        assert_eq!(&source[start..end], expected);
        if name == "push" {
            assert_eq!(state, "unresolved");
            assert_eq!(
                hint,
                if i % 4 == 0 {
                    "client.push"
                } else {
                    "client.push().push"
                }
            );
        }
    }
}

#[tokio::test]
async fn code_index_persistence_performance_suite_callers_quote_sites_beyond_the_symbol_prefix() {
    let mut source = String::from("fn finish(n: u32) {}\nfn large() {\n");
    source.push_str(&"    // 保留原始字节位置\n".repeat(400));
    let offset = source.len() + 4;
    source.push_str("    finish(123);\n}\n");
    let snapshot = crate::code::syntax_snapshot_for_tests(&[("src/large.rs", &source)]);
    let (store, _) = publish_syntax_snapshot(snapshot, source.len()).await;
    let hits = search(&store, "finish", CodeQueryKind::Callers).await;
    assert_eq!(hits[0].byte_range.start as usize, offset);
    assert!(
        hits[0].excerpt.contains("finish(123)"),
        "{}",
        hits[0].excerpt
    );
    assert!(!hits[0].excerpt.contains("保留原始字节位置"));
}

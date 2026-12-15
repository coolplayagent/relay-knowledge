use super::*;

#[test]
fn ambiguous_callee_score_prefers_concrete_source_body() {
    let source = candidate(
        "src/main/java/example/AnnotatedService.java",
        "public String handle(String value) { return normalize(value).trim(); }",
    );
    let interface = candidate(
        "src/main/java/example/ServiceContract.java",
        "T handle(T value);",
    );
    let fake = candidate(
        "src/test/java/example/FakeService.java",
        "String handle(String value) { return value; }",
    );

    assert!(
        ambiguous_callee_implementation_score(&source, false, 2.0)
            > ambiguous_callee_implementation_score(&interface, false, 2.0)
    );
    assert!(
        ambiguous_callee_implementation_score(&source, false, 2.0)
            > ambiguous_callee_implementation_score(&fake, false, 2.0)
    );
    assert_eq!(
        ambiguous_callee_implementation_score(&source, false, 4.0),
        AMBIGUOUS_CALLEE_IMPLEMENTATION_MAX_SCORE
    );
}

#[test]
fn ambiguous_callee_excerpt_uses_body_when_available() {
    let excerpt = ambiguous_callee_implementation_excerpt(
        "dispatch",
        "handle",
        "public String handle(String value)",
        Some("public String handle(String value) {\n return normalize(value).trim();\n}"),
        None,
    );

    assert!(excerpt.contains("normalize(value).trim()"));
}

#[test]
fn ambiguous_callee_context_accepts_same_directory_implementation() {
    let context = context("src/main/java/example/ServiceFactory.java", None);
    let candidate = candidate(
        "src/main/java/example/AnnotatedService.java",
        "public String handle(String value) { return normalize(value).trim(); }",
    );

    assert!(ambiguous_callee_context_score(&candidate, &context) > 0.0);
}

#[test]
fn ambiguous_callee_context_rejects_same_name_without_local_evidence() {
    let context = context("src/main/java/example/ServiceFactory.java", None);
    let candidate = candidate(
        "src/main/java/other/RemoteHandler.java",
        "public String handle(String value) { return value; }",
    );

    assert_eq!(ambiguous_callee_context_score(&candidate, &context), 0.0);
}

#[test]
fn ambiguous_callee_context_accepts_specific_target_hint() {
    let context = context(
        "src/main/java/example/ServiceFactory.java",
        Some("com.acme.worker.AnnotatedService.handle"),
    );
    let mut candidate = candidate(
        "src/main/java/worker/AnnotatedService.java",
        "public String handle(String value) { return normalize(value).trim(); }",
    );
    candidate.canonical_symbol_id =
        "repo://repo/com::acme::worker::AnnotatedService.handle".to_owned();

    assert!(ambiguous_callee_context_score(&candidate, &context) > 0.0);
}

#[test]
fn ambiguous_callee_candidate_scope_includes_target_hint_identity_terms() {
    let context = context(
        "src/main/java/example/ServiceFactory.java",
        Some("com.acme.worker.AnnotatedService.handle"),
    );
    let target_hint_terms = ambiguous_context_target_hint_term_sets(&[context]);
    let predicate = callee_candidate_scope_predicate(
        &["src/main/java/example/ServiceFactory.java".to_owned()],
        &[],
        &target_hint_terms,
    );

    assert!(target_hint_terms[0].contains(&"worker".to_owned()));
    assert!(target_hint_terms[0].contains(&"annotatedservice".to_owned()));
    assert!(!target_hint_terms[0].contains(&"handle".to_owned()));
    assert!(predicate.contains("canonical_symbol_id"), "{predicate}");
    assert!(predicate.contains("s.path IN (?)"), "{predicate}");
}

#[test]
fn ambiguous_callee_order_prioritizes_target_hint_identity_terms() {
    let context = context(
        "src/main/java/example/ServiceFactory.java",
        Some("com.acme.worker.AnnotatedService.handle"),
    );
    let target_hint_terms = ambiguous_context_target_hint_term_sets(&[context]);
    let expression = callee_candidate_target_hint_order_expression(&target_hint_terms);

    assert!(expression.starts_with("CASE WHEN"), "{expression}");
    assert!(expression.contains("canonical_symbol_id"), "{expression}");
    assert!(expression.contains("THEN 0 ELSE 1"), "{expression}");
}

#[test]
fn ambiguous_callee_lookup_uses_leaf_but_keeps_qualified_hint_terms() {
    let mut call_context = context(
        "src/main/java/example/ConnectorFactory.java",
        Some("net::C.connect"),
    );
    call_context.callee_name = "C.connect".to_owned();
    let lookup_names = ambiguous_context_callee_lookup_names(&[call_context]);

    assert_eq!(lookup_names, vec!["connect".to_owned()]);

    let mut call_context = context(
        "src/main/java/example/ConnectorFactory.java",
        Some("net::C.connect"),
    );
    call_context.callee_name = "C.connect".to_owned();
    let hint_terms = ambiguous_context_target_hint_term_sets(&[call_context]);

    assert!(hint_terms[0].contains(&"net".to_owned()));
    assert!(!hint_terms[0].contains(&"connect".to_owned()));
}

#[test]
fn ambiguous_callee_context_accepts_qualified_member_leaf() {
    let mut context = context(
        "src/main/java/example/ConnectorFactory.java",
        Some("net::C.connect"),
    );
    context.callee_name = "C.connect".to_owned();
    let mut candidate = candidate(
        "src/main/java/net/C.java",
        "public Connection connect(Target target) { return target.open(); }",
    );
    candidate.name = "connect".to_owned();
    candidate.signature = "public Connection connect(Target target)".to_owned();
    candidate.canonical_symbol_id = "repo://repo/net::C.connect".to_owned();

    assert!(ambiguous_callee_context_score(&candidate, &context) > 0.0);
}

#[test]
fn ambiguous_callee_contexts_keep_distinct_target_hints() {
    let contexts = ambiguous_callee_contexts(&[
        call_row("handle", Some("primary.Service.handle"), 10),
        call_row("handle", Some("fallback.Service.handle"), 11),
        call_row("handle", Some("primary.Service.handle"), 10),
    ]);

    assert_eq!(contexts.len(), 2);
    assert!(
        contexts
            .iter()
            .any(|context| context.target_hint.as_deref() == Some("primary.Service.handle"))
    );
    assert!(
        contexts
            .iter()
            .any(|context| context.target_hint.as_deref() == Some("fallback.Service.handle"))
    );
}

fn context(path: &str, target_hint: Option<&str>) -> AmbiguousCalleeContext {
    AmbiguousCalleeContext {
        java_return: None,
        callee_name: "handle".to_owned(),
        path: path.to_owned(),
        language_id: "java".to_owned(),
        line_range: range(10, 10),
        target_hint: target_hint.map(str::to_owned),
        caller_name: Some("dispatch".to_owned()),
        caller_signature: Some("void dispatch(Service service)".to_owned()),
        caller_excerpt: Some("return service.handle(payload);".to_owned()),
        caller_canonical_symbol_id: Some("repo://repo/ServiceFactory.dispatch".to_owned()),
    }
}

fn call_row(callee_name: &str, target_hint: Option<&str>, line: u32) -> CallRow {
    CallRow {
        byte_range: None,
        file_id: "file".to_owned(),
        path: "src/main/java/example/ServiceFactory.java".to_owned(),
        language_id: "java".to_owned(),
        is_generated: false,
        caller_symbol_snapshot_id: Some("caller".to_owned()),
        caller_name: Some("dispatch".to_owned()),
        callee_symbol_snapshot_id: None,
        callee_name: callee_name.to_owned(),
        line_range: range(line, line),
        caller_line_range: Some(range(1, 20)),
        target_hint: target_hint.map(str::to_owned),
        resolution_state: "ambiguous".to_owned(),
        confidence_basis_points: 5_000,
        confidence_tier: "ambiguous".to_owned(),
        caller_canonical_symbol_id: Some("repo://repo/ServiceFactory.dispatch".to_owned()),
        callee_canonical_symbol_id: None,
        caller_signature: Some("void dispatch(Service primary, Service fallback)".to_owned()),
        callee_signature: None,
        caller_excerpt: Some("primary.handle(payload); fallback.handle(payload);".to_owned()),
        callee_excerpt: None,
    }
}

fn range(start: u32, end: u32) -> RepositoryCodeRange {
    RepositoryCodeRange { start, end }
}

fn candidate(path: &str, body: &str) -> CalleeImplementationCandidate {
    CalleeImplementationCandidate {
        java_owner_header: None,
        java_owner_id: None,
        file_id: "file".to_owned(),
        path: path.to_owned(),
        language_id: "java".to_owned(),
        is_generated: false,
        symbol_snapshot_id: "symbol".to_owned(),
        canonical_symbol_id: "repo://repo/handle".to_owned(),
        name: "handle".to_owned(),
        signature: "public String handle(String value)".to_owned(),
        byte_range: RepositoryCodeRange { start: 0, end: 0 },
        line_range: RepositoryCodeRange { start: 1, end: 3 },
        body_excerpt: Some(body.to_owned()),
        parse_status: "parsed".to_owned(),
        degraded_reason: None,
    }
}

fn java_receiver_pair() -> [CallRow; 2] {
    let mut factory = call_row("acquire", Some("acquire"), 12);
    let mut member = call_row("execute", Some("acquire().execute"), 12);
    for row in [&mut factory, &mut member] {
        row.path = "src/Caller.java".into();
        row.caller_canonical_symbol_id = Some("demo.Caller.run".into());
    }
    factory.callee_symbol_snapshot_id = Some("producer".into());
    factory.callee_canonical_symbol_id = Some("demo.Caller.acquire".into());
    factory.callee_signature = Some("public Task<String> acquire() {".into());
    factory.byte_range = Some(range(80, 87));
    factory.resolution_state = "resolved".into();
    member.byte_range = Some(range(90, 97));
    member.resolution_state = "unresolved".into();
    [factory, member]
}

#[test]
fn java_receiver_needs_an_adjacent_resolved_factory_in_the_same_caller() {
    let mut rows = java_receiver_pair();
    assert_eq!(
        ambiguous_callee_contexts(&rows)[0]
            .java_return
            .as_ref()
            .map(|ty| ty.ty.as_str()),
        Some("Task<String>")
    );
    for shape in [
        "public Task<String> acquire(int n) {",
        "public Task<?> acquire() {",
        "public Task<List<T>> acquire() {",
        "public external.Task acquire() {",
        "public Task another() {",
        "public Task[] acquire() {",
        &"X".repeat(1025),
    ] {
        rows[0].callee_signature = Some(shape.into());
        assert!(ambiguous_callee_contexts(&rows).is_empty(), "{shape}");
    }
    for change in 0..12 {
        let mut rows = java_receiver_pair();
        match change {
            0 => rows[0].byte_range = None,
            1 => rows[0].byte_range = Some(range(10, 86)),
            2 => rows[0].file_id = "other".into(),
            3 => rows[0].caller_symbol_snapshot_id = Some("sibling".into()),
            4 => rows[0].callee_canonical_symbol_id = Some("demo.Other.acquire".into()),
            5 => rows[0].resolution_state = "unresolved".into(),
            6 => rows[1].target_hint = Some("other.acquire().execute".into()),
            7 => rows[1].target_hint = Some("acquire(id).execute".into()),
            8 => rows[1].target_hint = Some("acquire().other".into()),
            9 => rows[1].language_id = "kotlin".into(),
            10 => rows[1].callee_symbol_snapshot_id = Some("bound".into()),
            _ => rows[0].byte_range = Some(range(80, u32::MAX)),
        }
        assert!(ambiguous_callee_contexts(&rows).is_empty(), "{change}");
    }
    let [factory, member] = java_receiver_pair();
    let [duplicate, _] = java_receiver_pair();
    assert!(ambiguous_callee_contexts(&[factory, member, duplicate]).is_empty());
}

fn java_factory_database() -> Connection {
    let db = super::super::class_test_support::database();
    db.execute_batch("
        UPDATE code_repository_symbols SET type_owner_identity='java|demo|Caller',
            type_owner_json=json_object('relation','direct_member') WHERE symbol_snapshot_id='caller';
        INSERT INTO code_repository_symbols
            (repository_id,source_scope,symbol_snapshot_id,canonical_symbol_id,file_id,path,language_id,name,qualified_name,kind,signature,byte_start,byte_end,line_start,line_end,type_owner_identity,type_owner_json)
            SELECT repository_id,source_scope,'producer','demo.Caller.acquire',file_id,path,language_id,'acquire','demo.Caller.acquire','method','public Task<String> acquire() {',40,60,4,6,type_owner_identity,type_owner_json
            FROM code_repository_symbols WHERE symbol_snapshot_id='caller';
        UPDATE code_repository_symbols
           SET type_owner_json = json_set(type_owner_json, '$.resolution_state', 'resolved')
         WHERE type_owner_json IS NOT NULL;
        UPDATE code_repository_symbols SET signature = 'final class Target implements Task<String> {' WHERE symbol_snapshot_id = 'target';
        UPDATE code_repository_symbols SET signature = '@Override public void execute(String id) {' WHERE symbol_snapshot_id IN ('method', 'nested-method', 'sibling-method');
        UPDATE code_repository_symbols SET signature = 'class Other implements Task<Integer> {' WHERE symbol_snapshot_id = 'sibling';
        INSERT INTO code_repository_files (repository_id,source_scope,file_id,path,language_id,blob_hash,byte_len,line_count,parse_status,is_generated) SELECT repository_id,source_scope,'contract','src/Task.java',language_id,blob_hash,byte_len,line_count,parse_status,is_generated
          FROM code_repository_files WHERE file_id = 'target-file';
    ").unwrap();
    for (id, kind, name, relation, signature) in [
        (
            "api",
            "interface",
            "Task",
            "declaration",
            "interface Task<T> {",
        ),
        (
            "prototype",
            "method",
            "execute",
            "direct_member",
            "void execute(T id);",
        ),
    ] {
        let owner = serde_json::json!({"identity":"java|demo|Task", "target_hint":"Task", "relation":relation, "resolution_state":"resolved"});
        db.execute("INSERT INTO code_repository_symbols
            (repository_id,source_scope,symbol_snapshot_id,canonical_symbol_id,file_id,path,language_id,name,qualified_name,kind,signature,byte_start,byte_end,line_start,line_end,type_owner_identity,type_owner_json)
            VALUES ('repo','scope',?1,?1,'contract','src/Task.java','java',?2,?2,?3,?4,1,20,1,2,'java|demo|Task',?5)",
            rusqlite::params![id,name,kind,signature,owner.to_string()]).unwrap();
    }
    db
}

#[test]
fn java_implementation_hint_requires_visible_contract_and_declared_override() {
    use super::super::class_test_support::{request, status};

    let db = java_factory_database();
    let lookup = |request: &CodeRetrievalRequest| {
        search_ambiguous_callee_implementation_hits(&db, &status(), request, &java_receiver_pair())
            .unwrap()
    };
    let mut query = request("Caller.run", CodeQueryKind::Callees);
    let found = lookup(&query);
    assert_eq!(found.len(), 1);
    let hit = &found[0];
    assert_eq!(hit.path, "src/Target.java");
    assert_eq!(hit.symbol_snapshot_id.as_deref(), Some("method"));
    assert_eq!(hit.edge_target_hint.as_deref(), Some("acquire().execute"));
    assert_eq!(hit.edge_resolution_state.as_deref(), Some("inferred"));
    assert_eq!(hit.edge_confidence_tier.as_deref(), Some("inferred"));
    assert!(hit.excerpt.starts_with("Possible implementation"));
    assert_eq!(hit.call_site_bytes(CodeQueryKind::Callees), None);
    assert!(lookup(&request("Caller.run", CodeQueryKind::Callers)).is_empty());

    for (original, changed) in [
        ("java|demo|Task", "java|other|Task"),
        ("java|demo|Target", "java|other|Target"),
        ("java|demo|Caller", "java|other|Caller"),
        ("java|demo|Caller", "java|broken package|Caller"),
    ] {
        db.execute("UPDATE code_repository_symbols SET type_owner_identity=?1 WHERE type_owner_identity=?2", [changed, original]).unwrap();
        assert!(lookup(&query).is_empty(), "{changed}");
        db.execute("UPDATE code_repository_symbols SET type_owner_identity=?1 WHERE type_owner_identity=?2", [original, changed]).unwrap();
    }
    db.execute("UPDATE code_repository_symbols SET type_owner_identity='java|demo|Other' WHERE symbol_snapshot_id='producer'",[]).unwrap();
    assert!(lookup(&query).is_empty());
    db.execute("UPDATE code_repository_symbols SET type_owner_identity='java|demo|Caller' WHERE symbol_snapshot_id='producer'",[]).unwrap();
    assert_eq!(lookup(&query).len(), 1);
    query.repository.path_filters = vec!["src/Caller.java".into(), "src/Target.java".into()];
    assert!(lookup(&query).is_empty());
    query.repository.path_filters.clear();
    query.query_path_substrings = vec!["caller".into(), "target".into()];
    assert!(lookup(&query).is_empty());
    query.query_path_substrings = vec!["task".into(), "target".into()];
    assert!(lookup(&query).is_empty());
    query.query_path_substrings = vec!["sRC/".into()];
    assert_eq!(lookup(&query).len(), 1);
    query.query_path_substrings.clear();
    query.exclude_generated = true;
    db.execute(
        "UPDATE code_repository_files SET is_generated=1 WHERE file_id='contract'",
        [],
    )
    .unwrap();
    assert!(lookup(&query).is_empty());
    query.exclude_generated = false;
    db.execute("UPDATE code_repository_symbols SET signature='public void execute(String id) {' WHERE symbol_snapshot_id='method'",[]).unwrap();
    assert!(lookup(&query).is_empty());
    db.execute("UPDATE code_repository_symbols SET signature='@Override public void execute(String id) {' WHERE symbol_snapshot_id='method'",[]).unwrap();
    db.execute("UPDATE code_repository_symbols SET type_owner_identity='unknown' WHERE symbol_snapshot_id='method'",[]).unwrap();
    assert!(lookup(&query).is_empty());
}

#[test]
fn code_index_persistence_performance_suite_java_factory_candidates_use_scoped_lookups() {
    use super::super::class_test_support::{request, status};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    let db = java_factory_database();
    db.execute_batch("
        WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<16384)
        INSERT INTO code_repository_symbols
            (repository_id,source_scope,symbol_snapshot_id,canonical_symbol_id,file_id,path,language_id,name,qualified_name,kind,signature,byte_start,byte_end,line_start,line_end,type_owner_identity,type_owner_json)
            SELECT 'repo','scope','noise-'||x,'noise-'||x,'target-file','src/Target.java','java','noise'||x,'noise'||x,'method','',0,1,1,1,'java|demo|Target',json_object('relation','direct_member') FROM n;
        INSERT INTO code_repository_files (repository_id,source_scope,file_id,path,language_id,blob_hash,byte_len,line_count,parse_status,is_generated)
            SELECT repository_id,source_scope,'a-foreign','src/Adjacent.java',language_id,blob_hash,byte_len,line_count,parse_status,is_generated
              FROM code_repository_files WHERE file_id='target-file';
        WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<160)
        INSERT INTO code_repository_symbols
            (repository_id,source_scope,symbol_snapshot_id,canonical_symbol_id,file_id,path,language_id,name,qualified_name,kind,signature,byte_start,byte_end,line_start,line_end)
            SELECT 'repo','scope','other-'||x,'other-'||x,'a-foreign','src/Adjacent.java','java','execute','other.execute','method','',0,1,1,1 FROM n;
    ").unwrap();
    let mut query = request("Caller.run", CodeQueryKind::Callees);
    query.repository.path_filters = vec![
        "src/Caller.java".into(),
        "src/Target.java".into(),
        "src/Task.java".into(),
    ];
    let steps = Arc::new(AtomicUsize::new(0));
    let measured = steps.clone();
    db.progress_handler(
        100,
        Some(move || {
            measured.fetch_add(100, Ordering::Relaxed);
            false
        }),
    );
    let hits =
        search_ambiguous_callee_implementation_hits(&db, &status(), &query, &java_receiver_pair())
            .unwrap();
    db.progress_handler(0, None::<fn() -> bool>);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].symbol_snapshot_id.as_deref(), Some("method"));
    let cost = steps.load(Ordering::Relaxed);
    assert!(
        cost < 20_000,
        "scoped method and owner reads took {cost} VM steps"
    );
}

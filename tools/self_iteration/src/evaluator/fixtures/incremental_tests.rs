use super::*;

#[test]
fn incremental_paths_must_stay_inside_the_generated_repository() {
    assert_eq!(
        safe_incremental_path("src/new.rs").expect("safe path"),
        Path::new("src/new.rs")
    );
    for path in ["", ".", "../outside", "/absolute", "nested\\outside"] {
        assert!(safe_incremental_path(path).is_err(), "{path:?} should fail");
    }
}

#[test]
fn generated_delta_replaces_half_the_callers_without_dropping_sites() {
    let fixture = serde_json::json!({
        "generated_fixture": MANY_CALLS_FIXTURE,
        "generated_incremental_fixture": "index_performance_many_calls_delta_v1",
    });
    let changes = incremental_changes(&fixture).unwrap();
    assert_eq!(changes.len(), 64);
    for (index, change) in changes.iter().enumerate() {
        let (path, source) = many_calls_source(index, 0);
        assert_eq!(change["path"], path);
        let changed = change["content"].as_str().unwrap();
        assert_eq!(changed, source.replacen("value ^ 0", "value ^ 70", 1));
        assert_ne!(changed, source);
        assert_eq!(changed.matches("value = rk_step_").count(), 320);
    }
    for (key, invalid) in [
        ("generated_fixture", Value::Null),
        ("generated_incremental_fixture", Value::from("unknown")),
        ("incremental_changes", serde_json::json!([])),
    ] {
        let mut config = fixture.clone();
        config[key] = invalid;
        assert!(incremental_changes(&config).is_err());
    }
    let explicit = serde_json::json!({"incremental_changes":[{"path":"a.rs","delete":true}]});
    let unchanged = incremental_changes(&explicit).unwrap();
    assert!(matches!(unchanged, Cow::Borrowed(_)));
    assert_eq!(unchanged[0], explicit["incremental_changes"][0]);
}

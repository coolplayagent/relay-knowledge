use super::*;

#[test]
fn parser_worker_count_keeps_tiny_batches_serial() {
    assert_eq!(worker_count(7, 32 * 1024), 1);
}

#[test]
fn parser_worker_count_scales_with_bounded_batch_work() {
    let available = thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1);
    let workers = worker_count(96, 4 * 1024 * 1024);

    assert_eq!(workers, available.min(8).min(96));
    assert!(workers >= 1);
}

#[test]
fn parser_worker_count_caps_thread_fanout_for_small_byte_batches() {
    let available = thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1);
    let workers = worker_count(40, 128 * 1024);

    assert_eq!(workers, available.min(3).min(40));
}

#[test]
fn code_index_persistence_performance_suite_worker_merge_matches_serial_extraction() {
    let registration = crate::domain::CodeRepositoryRegistration::new(
        "repo",
        "alias",
        "/tmp/fixture",
        Vec::new(),
        Vec::new(),
    )
    .unwrap();
    let template = SnapshotBuild::new(
        &registration,
        "head".to_owned(),
        "tree".to_owned(),
        false,
        64,
        0,
    );
    let sources = (0..64)
        .rev()
        .map(|i| {
            let text = if i == 5 {
                "fn broken( {".to_owned()
            } else {
                format!(
                    "pub fn test_{i}() {{ helper_{}(); }}\nfn helper_{i}() {{}}\n",
                    (i + 1) % 64
                )
            };
            (format!("src/file_{i}.rs"), text)
        })
        .collect::<Vec<_>>();
    let files = sources
        .iter()
        .map(|(path, source)| (path.as_str(), source.as_bytes()))
        .collect::<Vec<_>>();
    let mut serial = template.clone();
    for &(path, bytes) in &files {
        parse_indexed_file(&mut serial, path, bytes).unwrap();
    }

    let mut merged = template.clone();
    let parts = parse_files(&template, &files).unwrap();
    assert_eq!(parts.len(), files.len());
    for part in parts {
        merged.append_file_records(part);
    }
    assert_eq!(merged.finish(), serial.finish());
    assert!(parse_files(&template, &[]).unwrap().is_empty());
    assert!(template.files.is_empty());
}

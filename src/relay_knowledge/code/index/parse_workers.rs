//! Parses a pre-admitted file group on scoped workers and restores input order.

use std::{
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use super::{CodeIndexError, parse_indexed_file, snapshot::SnapshotBuild};

const MIN_PARALLEL_PARSE_FILES: usize = 12;
const MIN_PARALLEL_PARSE_BYTES: usize = 256 * 1024;
const TARGET_PARSE_FILES_PER_WORKER: usize = 16;
const TARGET_PARSE_BYTES_PER_WORKER: usize = 512 * 1024;

/// Borrow one bounded fetch group. The template contains only the verified
/// scope and empty record buffers. Resolve cross-file identities after merging.
pub(super) fn parse_files(
    template: &SnapshotBuild,
    files: &[(&str, &[u8])],
) -> Result<Vec<SnapshotBuild>, CodeIndexError> {
    let total_bytes = files
        .iter()
        .fold(0usize, |total, (_, blob)| total.saturating_add(blob.len()));
    let workers = worker_count(files.len(), total_bytes);
    let parse = |(path, bytes): &(&str, &[u8])| {
        let mut file = template.clone();
        parse_indexed_file(&mut file, path, bytes)?;
        Ok::<_, CodeIndexError>(file)
    };
    if workers <= 1 {
        return files.iter().map(parse).collect();
    }

    let next = AtomicUsize::new(0);
    let mut output = thread::scope(|scope| {
        let mut handles = Vec::with_capacity(workers);
        for _ in 0..workers {
            handles.push(thread::Builder::new().spawn_scoped(scope, || {
                let mut parsed = Vec::with_capacity(files.len().div_ceil(workers));
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(input) = files.get(index) else { break };
                    let result = parse(input);
                    if result.is_err() {
                        // All earlier indices are already claimed. Join those
                        // workers and report the earliest error in input order.
                        next.store(files.len(), Ordering::Relaxed);
                    }
                    parsed.push((index, result));
                }
                parsed
            })?);
        }
        let mut output = Vec::with_capacity(files.len());
        for handle in handles {
            let parsed = handle.join().map_err(|_| {
                CodeIndexError::InvalidInput("code parser worker panicked".to_owned())
            })?;
            output.extend(parsed);
        }
        Ok::<_, CodeIndexError>(output)
    })?;
    output.sort_unstable_by_key(|(index, _)| *index);
    output.into_iter().map(|(_, file)| file).collect()
}

fn worker_count(item_count: usize, total_bytes: usize) -> usize {
    if item_count == 0 {
        return 0;
    }
    if item_count < MIN_PARALLEL_PARSE_FILES && total_bytes < MIN_PARALLEL_PARSE_BYTES {
        return 1;
    }
    let desired_workers = item_count
        .div_ceil(TARGET_PARSE_FILES_PER_WORKER)
        .max(total_bytes.div_ceil(TARGET_PARSE_BYTES_PER_WORKER))
        .max(1);

    thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1)
        .min(item_count)
        .min(desired_workers)
}

#[cfg(test)]
#[path = "parse_workers_tests.rs"]
mod tests;

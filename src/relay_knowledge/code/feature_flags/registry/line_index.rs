//! Per-file line boundaries and the most recent adjacent annotation lookups.
use std::cell::{OnceCell, RefCell};

use super::super::FeatureFlagFileInput;
use crate::domain::CodeConfigMetadata;

#[derive(Default)]
pub(crate) struct LineIndex {
    breaks: OnceCell<Vec<usize>>,
    // A declaration and its declarators may alternate between two lines.
    // Cache only the bounded evidence, never a source slice or a whole record.
    recent: RefCell<[Option<LineAnnotation>; 2]>,
}

struct LineAnnotation {
    start: usize,
    domain: Option<String>,
    hot_reload: Option<bool>,
}

impl FeatureFlagFileInput<'_> {
    fn line_breaks(&self) -> &[usize] {
        self.line_index.breaks.get_or_init(|| {
            let bytes = self.content.as_bytes();
            bytes
                .iter()
                .enumerate()
                .filter_map(|(index, byte)| {
                    (*byte == b'\r'
                        || (*byte == b'\n' && (index == 0 || bytes[index - 1] != b'\r')))
                        .then_some(index)
                })
                .collect()
        })
    }

    pub(super) fn line_number(&self, offset: usize) -> usize {
        1 + self.line_breaks().partition_point(|index| *index < offset)
    }

    fn line_start(&self, offset: usize) -> usize {
        let bytes = self.content.as_bytes();
        if offset == 0 || matches!(bytes[offset - 1], b'\r' | b'\n') {
            return offset;
        }
        let breaks = self.line_breaks();
        let count = breaks.partition_point(|index| *index < offset);
        let Some(&last) = breaks[..count].last() else {
            return 0;
        };
        // The index stores only the CR of a CRLF pair. An offset inside
        // that pair was handled by the prefix check above.
        last + 1 + usize::from(bytes[last] == b'\r' && bytes.get(last + 1) == Some(&b'\n'))
    }

    pub(super) fn annotate_line(
        &self,
        offset: usize,
        metadata: &mut CodeConfigMetadata,
        read: impl FnOnce(usize, &mut CodeConfigMetadata),
    ) {
        let start = self.line_start(offset);
        {
            let mut recent = self.line_index.recent.borrow_mut();
            for (index, entry) in recent.iter().enumerate() {
                if let Some(hit) = entry.as_ref().filter(|item| item.start == start) {
                    metadata.domain.clone_from(&hit.domain);
                    metadata.hot_reload = hit.hot_reload;
                    recent.swap(0, index);
                    return;
                }
            }
        }
        read(start, metadata);
        let mut recent = self.line_index.recent.borrow_mut();
        recent[1] = recent[0].take();
        recent[0] = Some(LineAnnotation {
            start,
            domain: metadata.domain.clone(),
            hot_reload: metadata.hot_reload,
        });
    }
}

#[cfg(test)]
#[path = "line_index_tests.rs"]
mod tests;

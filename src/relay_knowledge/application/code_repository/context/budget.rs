//! Counts compact JSON bytes without building repeated copies of a context pack.

use std::io::{self, Write};

use serde::Serialize;

use crate::domain::{CodeGraphContextPack, CodeRetrievalHit, CodeRetrievalLayer};

#[derive(Default)]
struct ByteCount(usize);

impl Write for ByteCount {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self.0.saturating_add(bytes.len());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn json_bytes(value: &impl Serialize) -> usize {
    let mut size = ByteCount::default();
    serde_json::to_writer(&mut size, value).expect("context payloads have JSON-compatible fields");
    size.0
}

fn drop_last<T: Serialize>(items: &mut Vec<T>, bytes: &mut usize) {
    if let Some(item) = items.pop() {
        // A nonempty remainder also loses the comma that preceded the last item.
        *bytes -= json_bytes(&item) + usize::from(!items.is_empty());
    }
}

/// A text window covering a more precise reference in this same snapshot
/// has lower priority under pressure. Keep independent lexical evidence.
/// There are at most three expansions of four references each, so the
/// reverse scan needs no additional index, sorting or copied identifiers.
fn trim_covered_windows(hits: &mut Vec<CodeRetrievalHit>, bytes: &mut usize, limit: usize) {
    use CodeRetrievalLayer::{Lexical, Reference, TextFallback};
    for index in (0..hits.len()).rev() {
        if *bytes <= limit {
            break;
        }
        let window = &hits[index];
        if !window.retrieval_layers.contains(&TextFallback)
            || !window
                .retrieval_layers
                .iter()
                .all(|layer| matches!(layer, Lexical | TextFallback))
            || window.edge_kind.is_some()
        {
            continue;
        }
        if hits.iter().any(|hit| {
            hit.retrieval_layers.contains(&Reference)
                && hit.same_undegraded_file(window)
                && window.byte_range.start <= hit.byte_range.start
                && hit.byte_range.start < hit.byte_range.end
                && hit.byte_range.end <= window.byte_range.end
                && window.line_range.start <= hit.line_range.start
                && hit.line_range.end <= window.line_range.end
        }) {
            // The typed reference remains, so removal always drops a comma.
            *bytes -= json_bytes(&hits.remove(index)) + 1;
        }
    }
}

/// A caller result identifies the enclosing symbol but its byte span identifies
/// the call. A reference identifies the target and the precise source lines.
/// Only fold projections of the same occurrence with identical edge evidence.
fn same_resolved_call_site(caller: &CodeRetrievalHit, reference: &CodeRetrievalHit) -> bool {
    caller.retrieval_layers == [CodeRetrievalLayer::CallGraph]
        && reference.retrieval_layers == [CodeRetrievalLayer::Reference]
        && caller.edge_kind.as_deref() == Some("call")
        && caller.edge_kind == reference.edge_kind
        && caller.edge_resolution_state.as_deref() == Some("resolved")
        && caller.edge_resolution_state == reference.edge_resolution_state
        && caller
            .edge_target_hint
            .as_deref()
            .is_some_and(|s| !s.is_empty())
        && caller.edge_target_hint == reference.edge_target_hint
        && caller.edge_confidence_basis_points == reference.edge_confidence_basis_points
        && caller.edge_confidence_tier == reference.edge_confidence_tier
        && caller.byte_range.start < caller.byte_range.end
        && caller.byte_range == reference.byte_range
        && caller.line_range.start > 0
        && caller.line_range.start <= reference.line_range.start
        && reference.line_range.start <= reference.line_range.end
        && reference.line_range.end <= caller.line_range.end
        && caller.file_id.as_deref().is_some_and(|s| !s.is_empty())
        && caller.language_id == reference.language_id
        && caller.index_versions == reference.index_versions
        && caller.staleness_hint == reference.staleness_hint
        && caller.same_undegraded_file(reference)
}

/// The retained entry must identify the reference target and contain the
/// outgoing call. Equal search terms alone do not identify a call chain.
fn links_through_entry(
    reference: &CodeRetrievalHit,
    entry: &CodeRetrievalHit,
    callee: &CodeRetrievalHit,
) -> bool {
    !entry.stale
        && entry.edge_kind.is_none()
        && entry
            .retrieval_layers
            .contains(&CodeRetrievalLayer::Definition)
        && !entry
            .retrieval_layers
            .contains(&CodeRetrievalLayer::TextFallback)
        && entry
            .symbol_snapshot_id
            .as_deref()
            .is_some_and(|s| !s.is_empty())
        && entry.symbol_snapshot_id == reference.symbol_snapshot_id
        && entry
            .canonical_symbol_id
            .as_deref()
            .is_some_and(|s| !s.is_empty())
        && entry.canonical_symbol_id == reference.canonical_symbol_id
        && entry.index_versions == reference.index_versions
        && entry.same_undegraded_snapshot(reference)
        && callee.retrieval_layers == [CodeRetrievalLayer::CallGraph]
        && callee.edge_kind.as_deref() == Some("call")
        && entry.byte_range.start <= callee.byte_range.start
        && callee.byte_range.start < callee.byte_range.end
        && callee.byte_range.end <= entry.byte_range.end
        && entry.file_id.as_deref().is_some_and(|s| !s.is_empty())
        && entry.language_id == callee.language_id
        && entry.index_versions == callee.index_versions
        && entry.same_undegraded_file(callee)
}

/// At the last pair of directions, try one lossless location merge before
/// dropping an edge. An unsuccessful attempt leaves all families untouched.
fn fold_call_site(pack: &mut CodeGraphContextPack, bytes: &mut usize, limit: usize) -> bool {
    let ([entry], [reference], [a, b], [left, right]) = (
        pack.entry_points.as_slice(),
        pack.related_symbols.as_slice(),
        pack.graph_paths.as_slice(),
        pack.impact_hints.as_mut_slice(),
    ) else {
        return false;
    };
    let (caller, callee, hint) = match (left.relationship.as_str(), right.relationship.as_str()) {
        ("caller", "callee") => (a, b, left),
        ("callee", "caller") => (b, a, right),
        _ => return false,
    };
    if hint.call_site_line_range.is_some()
        || !same_resolved_call_site(caller, reference)
        || !links_through_entry(reference, entry, callee)
    {
        return false;
    }
    let before = json_bytes(hint);
    hint.call_site_line_range = Some(reference.line_range.clone());
    let merged = *bytes - json_bytes(reference) - before + json_bytes(hint);
    if merged > limit {
        hint.call_site_line_range = None;
        return false;
    }
    pack.related_symbols.clear();
    *bytes = merged;
    true
}

enum Location {
    Entry,
    Related(usize),
    Graph(usize),
}

struct DeferredExcerpt {
    location: Location,
    escaped_bytes: usize,
    text: String,
}

impl DeferredExcerpt {
    fn take(location: Location, excerpt: &mut String, bytes: &mut usize) -> Self {
        // The serialized hit retains the two quotes around its empty string.
        let escaped_bytes = json_bytes(excerpt) - 2;
        *bytes -= escaped_bytes;
        Self {
            location,
            escaped_bytes,
            text: std::mem::take(excerpt),
        }
    }
}

/// Retain evidence from each family before spending the remaining budget
/// on lower-ranked hits. A repeated call site can travel with its caller.
pub(super) fn pack_to_budget(pack: &mut CodeGraphContextPack, limit: usize) -> (usize, bool) {
    let mut bytes = json_bytes(pack);
    let original = bytes;
    while bytes > limit && !pack.code_excerpts.is_empty() {
        drop_last(&mut pack.code_excerpts, &mut bytes);
    }
    trim_covered_windows(&mut pack.related_symbols, &mut bytes, limit);
    // Preserve the exact text until the final locations are known. Dropping
    // a large low-ranked hit can free room for several higher-ranked excerpts.
    let mut deferred = Vec::new();
    for (graph, hits) in [
        (true, &mut pack.graph_paths),
        (false, &mut pack.related_symbols),
    ] {
        for (index, hit) in hits.iter_mut().enumerate().rev() {
            if bytes <= limit {
                break;
            }
            if !hit.excerpt.is_empty() {
                let location = if graph {
                    Location::Graph(index)
                } else {
                    Location::Related(index)
                };
                deferred.push(DeferredExcerpt::take(
                    location,
                    &mut hit.excerpt,
                    &mut bytes,
                ));
            }
        }
    }
    while bytes > limit {
        let largest = pack
            .entry_points
            .len()
            .max(pack.related_symbols.len())
            .max(pack.graph_paths.len())
            .max(pack.business_context.len());
        if largest <= 1 {
            break;
        }
        if pack.entry_points.len() == largest {
            drop_last(&mut pack.entry_points, &mut bytes);
        } else if pack.related_symbols.len() == largest {
            drop_last(&mut pack.related_symbols, &mut bytes);
        } else if pack.graph_paths.len() == largest {
            if largest == 2 && fold_call_site(pack, &mut bytes, limit) {
                break;
            }
            drop_last(&mut pack.graph_paths, &mut bytes);
            drop_last(&mut pack.impact_hints, &mut bytes);
        } else {
            drop_last(&mut pack.business_context, &mut bytes);
        }
    }
    if bytes > limit
        && let Some(entry) = pack.entry_points.first_mut()
        && !entry.excerpt.is_empty()
    {
        deferred.push(DeferredExcerpt::take(
            Location::Entry,
            &mut entry.excerpt,
            &mut bytes,
        ));
    }
    if bytes > limit {
        drop_last(&mut pack.related_symbols, &mut bytes);
    }
    if bytes > limit && !pack.business_context.is_empty() {
        drop_last(&mut pack.business_context, &mut bytes);
        // This field alone has skip_serializing_if = "Vec::is_empty".
        bytes -= r#""business_context":[],"#.len();
    }
    if bytes > limit {
        drop_last(&mut pack.graph_paths, &mut bytes);
        drop_last(&mut pack.impact_hints, &mut bytes);
    }
    if bytes > limit {
        drop_last(&mut pack.entry_points, &mut bytes);
    }
    // Restore surviving locations in priority order, starting with the entry.
    for excerpt in deferred.into_iter().rev() {
        let hit = match excerpt.location {
            Location::Entry => pack.entry_points.first_mut(),
            Location::Related(index) => pack.related_symbols.get_mut(index),
            Location::Graph(index) => pack.graph_paths.get_mut(index),
        };
        if excerpt.escaped_bytes <= limit.saturating_sub(bytes)
            && let Some(hit) = hit
        {
            bytes += excerpt.escaped_bytes;
            hit.excerpt = excerpt.text;
        }
    }
    debug_assert_eq!(bytes, json_bytes(pack));
    (bytes, bytes < original)
}

#[cfg(test)]
#[path = "budget_tests.rs"]
mod tests;

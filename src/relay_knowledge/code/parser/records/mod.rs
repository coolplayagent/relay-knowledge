//! Stable symbol and reference record materialization.
mod call_receivers;
mod cgo;
mod java_receivers;
mod rust_receivers;
pub(super) use call_receivers::bind_call_receivers;

#[cfg(test)]
#[path = "doc_comments_tests.rs"]
mod doc_comments_tests;

use std::collections::HashSet;

use crate::domain::{
    RepositoryCodeRange, RepositoryCodeReferenceRecord, RepositoryCodeSymbolRecord,
};

use super::super::{
    CodeIndexError,
    languages::{
        doc_comment_text, python_builtin_type_reference, strip_supported_extension,
        typescript_builtin_type_reference,
    },
    stable_id,
};
use super::{
    FileParseContext, FileParseOutput, ReferenceDedupKey,
    nodes::SyntaxRange,
    recovery::{
        decorated_function_error_body_is_statement_like,
        decorated_function_head_has_recovery_decorator, decorated_function_head_text,
    },
    syntax::TagCapture,
};

pub(super) fn records_from_captures(
    context: &FileParseContext<'_>,
    captures: Vec<TagCapture>,
    output: &mut FileParseOutput,
) -> Result<(), CodeIndexError> {
    let mut seen_symbols = HashSet::new();
    let mut seen_references = HashSet::new();
    for capture in captures {
        if capture.capture_kind.starts_with("definition.") {
            if context.language_id == "c" && capture.capture_kind == "definition.function" {
                continue;
            }
            if context.language_id == "cpp"
                && capture.capture_kind == "definition.function"
                && capture.target_has_error
            {
                continue;
            }
            if context.language_id == "cpp"
                && capture.capture_kind == "definition.function"
                && capture
                    .target_node
                    .line_start
                    .checked_sub(1)
                    .and_then(|index| context.content.lines().nth(index))
                    .is_some_and(|line| line.contains(&format!("~{}", capture.name)))
            {
                continue;
            }
            let kind = capture.capture_kind.trim_start_matches("definition.");
            let key = (
                capture.name.clone(),
                capture.target_node.byte_start,
                capture.target_node.byte_end,
                kind.to_owned(),
            );
            if seen_symbols.insert(key) {
                let symbol = symbol_record_with_doc_owner(
                    context,
                    &capture.name,
                    kind,
                    &capture.target_node,
                    &capture.name,
                    capture.doc_owner_node.byte_start,
                )?;
                if cpp_function_capture_should_be_skipped(context, &capture, &symbol) {
                    continue;
                }
                upsert_symbol(output, symbol);
            }
        } else if capture.capture_kind.starts_with("reference.") {
            let kind = capture.capture_kind.trim_start_matches("reference.");
            if reference_capture_should_be_skipped(context, &capture, kind) {
                continue;
            }
            let key = (
                capture.name.clone(),
                capture.name_node.byte_start,
                capture.name_node.byte_end,
                kind.to_owned(),
            );
            if seen_references.insert(key) {
                upsert_reference(
                    output,
                    reference_record(context, &capture.name, kind, &capture.name_node)?,
                );
            }
        }
    }

    Ok(())
}

fn reference_capture_should_be_skipped(
    context: &FileParseContext<'_>,
    capture: &TagCapture,
    kind: &str,
) -> bool {
    local_type_parameter_capture(context, capture, kind)
        || typescript_builtin_type_capture(context, capture, kind)
        || python_builtin_type_capture(context, capture, kind)
}

fn local_type_parameter_capture(
    context: &FileParseContext<'_>,
    capture: &TagCapture,
    kind: &str,
) -> bool {
    kind == "type"
        && matches!(context.language_id, "python" | "typescript" | "tsx")
        && capture.local_type_parameter
}

fn typescript_builtin_type_capture(
    context: &FileParseContext<'_>,
    capture: &TagCapture,
    kind: &str,
) -> bool {
    kind == "type"
        && matches!(context.language_id, "typescript" | "tsx")
        && typescript_builtin_type_reference(&capture.name)
}

fn python_builtin_type_capture(
    context: &FileParseContext<'_>,
    capture: &TagCapture,
    kind: &str,
) -> bool {
    kind == "type"
        && context.language_id == "python"
        && python_builtin_type_reference(&capture.name)
}

fn cpp_function_capture_should_be_skipped(
    context: &FileParseContext<'_>,
    capture: &TagCapture,
    symbol: &RepositoryCodeSymbolRecord,
) -> bool {
    context.language_id == "cpp"
        && symbol.kind == "function"
        && (cpp_function_signature_is_destructor(&symbol.signature, &symbol.name)
            || cpp_decorated_capture_has_invalid_body(context.content, &capture.target_node))
}

fn cpp_function_signature_is_destructor(signature: &str, name: &str) -> bool {
    let head = signature.split(['{', ';']).next().unwrap_or(signature);
    head.contains(&format!("::~{name}("))
}

fn cpp_decorated_capture_has_invalid_body(content: &str, range: &SyntaxRange) -> bool {
    let Some(start) = decorated_capture_start(content, range.byte_start) else {
        return false;
    };
    let Some(end) = function_body_end(content, range.byte_end) else {
        return false;
    };
    let text = &content[start..end];
    decorated_function_head_text(text).is_some_and(|head| {
        decorated_function_head_has_recovery_decorator(head)
            && !decorated_function_error_body_is_statement_like(text)
    })
}

fn decorated_capture_start(content: &str, byte_start: usize) -> Option<usize> {
    let prefix = content.get(..byte_start)?;
    let line_start = prefix.rfind('\n').map_or(0, |index| index + 1);
    let previous_line_end = line_start.checked_sub(1)?;
    let previous_line_start = content[..previous_line_end]
        .rfind('\n')
        .map_or(0, |index| index + 1);
    let previous = content[previous_line_start..previous_line_end].trim();
    if previous.contains("__always_inline")
        || previous.contains("__attribute")
        || previous.contains("__declspec")
        || previous.contains("attribute")
    {
        Some(previous_line_start)
    } else {
        Some(line_start)
    }
}

fn function_body_end(content: &str, byte_start: usize) -> Option<usize> {
    let body_start = content.get(byte_start..)?.find('{')? + byte_start;
    let mut depth = 0isize;
    for (offset, character) in content[body_start..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(body_start + offset + character.len_utf8());
                }
            }
            _ => {}
        }
    }
    None
}

pub(super) fn upsert_symbol(output: &mut FileParseOutput, mut symbol: RepositoryCodeSymbolRecord) {
    if symbol.kind == "function"
        && cpp_function_signature_is_destructor(&symbol.signature, &symbol.name)
    {
        return;
    }
    let candidate_key = symbol_candidate_key(&symbol);
    let existing_index = output
        .symbol_snapshot_indices
        .get(&symbol.symbol_snapshot_id)
        .copied()
        .or_else(|| {
            output
                .symbol_candidate_indices
                .get(&candidate_key)
                .and_then(|indices| {
                    indices.iter().copied().find(|index| {
                        let existing = &output.symbols[*index];
                        existing.path == symbol.path
                            && symbol_kinds_overlap(&existing.kind, &symbol.kind)
                            && !symbols_have_distinct_scoped_identities(existing, &symbol)
                            && ranges_overlap(
                                existing.byte_range.start,
                                existing.byte_range.end,
                                symbol.byte_range.start,
                                symbol.byte_range.end,
                            )
                    })
                })
        });
    if let Some(existing_index) = existing_index {
        let existing = &output.symbols[existing_index];
        if symbol.doc_comment.is_none() {
            symbol.doc_comment.clone_from(&existing.doc_comment);
        }
        let existing_width = existing
            .byte_range
            .end
            .saturating_sub(existing.byte_range.start);
        let symbol_width = symbol
            .byte_range
            .end
            .saturating_sub(symbol.byte_range.start);
        if symbol_width > existing_width || symbol_preferred_over_existing(&symbol, existing) {
            let previous_id = existing.symbol_snapshot_id.clone();
            let previous_key = symbol_candidate_key(existing);
            output.symbols[existing_index] = symbol;
            let replacement = &output.symbols[existing_index];
            output.symbol_snapshot_indices.remove(&previous_id);
            output
                .symbol_snapshot_indices
                .insert(replacement.symbol_snapshot_id.clone(), existing_index);
            if previous_key != candidate_key {
                if let Some(indices) = output.symbol_candidate_indices.get_mut(&previous_key) {
                    indices.retain(|index| *index != existing_index);
                }
                output
                    .symbol_candidate_indices
                    .entry(candidate_key)
                    .or_default()
                    .push(existing_index);
            }
        }
        return;
    }

    let symbol_index = output.symbols.len();
    output
        .symbol_snapshot_indices
        .insert(symbol.symbol_snapshot_id.clone(), symbol_index);
    output
        .symbol_candidate_indices
        .entry(candidate_key)
        .or_default()
        .push(symbol_index);
    output.symbols.push(symbol);
}

fn symbol_candidate_key(symbol: &RepositoryCodeSymbolRecord) -> (String, u32) {
    (symbol.name.clone(), symbol.line_range.start)
}

fn ranges_overlap(left_start: u32, left_end: u32, right_start: u32, right_end: u32) -> bool {
    left_start < right_end && right_start < left_end
}

fn symbol_kinds_overlap(left: &str, right: &str) -> bool {
    left == right
        || (function_like_symbol_kind(left) && function_like_symbol_kind(right))
        || (function_like_symbol_kind(left) && value_like_symbol_kind(right))
        || (value_like_symbol_kind(left) && function_like_symbol_kind(right))
        || (type_like_symbol_kind(left) && type_like_symbol_kind(right))
        || matches!(
            (left, right),
            ("function", "function_declaration")
                | ("function_declaration", "function")
                | ("macro", "function")
                | ("function", "macro")
        )
}

fn function_like_symbol_kind(kind: &str) -> bool {
    matches!(
        kind,
        "constructor" | "function" | "function_declaration" | "method"
    )
}

fn type_like_symbol_kind(kind: &str) -> bool {
    matches!(kind, "class" | "interface" | "struct" | "type")
}

fn value_like_symbol_kind(kind: &str) -> bool {
    matches!(kind, "constant" | "variable")
}

fn symbol_preferred_over_existing(
    symbol: &RepositoryCodeSymbolRecord,
    existing: &RepositoryCodeSymbolRecord,
) -> bool {
    (matches!(symbol.kind.as_str(), "function" | "macro")
        && !matches!(
            existing.kind.as_str(),
            "constructor" | "function" | "macro" | "method"
        ))
        || (specific_type_symbol_kind(&symbol.kind) && existing.kind == "type")
}

fn specific_type_symbol_kind(kind: &str) -> bool {
    matches!(kind, "class" | "interface" | "struct")
}

fn symbols_have_distinct_scoped_identities(
    left: &RepositoryCodeSymbolRecord,
    right: &RepositoryCodeSymbolRecord,
) -> bool {
    left.name == right.name
        && left.kind == right.kind
        && scoped_qualified_suffix(left) != scoped_qualified_suffix(right)
}

fn scoped_qualified_suffix(symbol: &RepositoryCodeSymbolRecord) -> bool {
    symbol
        .qualified_name
        .ends_with(&format!(".{}", symbol.name))
}

pub(super) fn upsert_reference(
    output: &mut FileParseOutput,
    reference: RepositoryCodeReferenceRecord,
) {
    if !output
        .reference_keys
        .insert(reference_dedup_key(&reference))
    {
        return;
    }

    output.references.push(reference);
}

fn reference_dedup_key(reference: &RepositoryCodeReferenceRecord) -> ReferenceDedupKey {
    (
        reference.name.clone(),
        reference.line_range.start,
        reference.byte_range.start,
        reference.byte_range.end,
    )
}

pub(super) fn symbol_record(
    context: &FileParseContext<'_>,
    name: &str,
    kind: &str,
    range: &SyntaxRange,
) -> Result<RepositoryCodeSymbolRecord, CodeIndexError> {
    symbol_record_with_qualified_suffix(context, name, kind, range, name)
}

pub(super) fn symbol_record_with_qualified_suffix(
    context: &FileParseContext<'_>,
    name: &str,
    kind: &str,
    range: &SyntaxRange,
    qualified_suffix: &str,
) -> Result<RepositoryCodeSymbolRecord, CodeIndexError> {
    symbol_record_with_doc_owner(
        context,
        name,
        kind,
        range,
        qualified_suffix,
        range.byte_start,
    )
}

fn symbol_record_with_doc_owner(
    context: &FileParseContext<'_>,
    name: &str,
    kind: &str,
    range: &SyntaxRange,
    qualified_suffix: &str,
    doc_owner_byte_start: usize,
) -> Result<RepositoryCodeSymbolRecord, CodeIndexError> {
    let signature = normalized_symbol_signature(context, name, kind, range);
    let qualified_name = format!("{}::{qualified_suffix}", module_path(context.path));
    let symbol_snapshot_id = stable_id(
        "symbol",
        [
            &context.build.repository_id,
            &context.build.source_scope,
            context.path,
            &qualified_name,
            &range.byte_start.to_string(),
            &range.byte_end.to_string(),
        ],
    );

    Ok(RepositoryCodeSymbolRecord {
        type_owner: None,
        repository_id: context.build.repository_id.clone(),
        source_scope: context.build.source_scope.clone(),
        symbol_snapshot_id,
        canonical_symbol_id: qualified_name.clone(),
        file_id: context.file_id.to_owned(),
        path: context.path.to_owned(),
        language_id: context.language_id.to_owned(),
        name: name.to_owned(),
        qualified_name,
        kind: kind.to_owned(),
        signature,
        doc_comment: doc_comment_before(
            context.content,
            doc_owner_byte_start,
            context.language_id,
            kind,
        ),
        byte_range: RepositoryCodeRange::new("byte_range", range.byte_start, range.byte_end)
            .map_err(|error| CodeIndexError::InvalidInput(error.to_string()))?,
        line_range: RepositoryCodeRange::new("line_range", range.line_start, range.line_end)
            .map_err(|error| CodeIndexError::InvalidInput(error.to_string()))?,
        symbol_role: None,
    })
}

fn normalized_symbol_signature(
    context: &FileParseContext<'_>,
    name: &str,
    kind: &str,
    range: &SyntaxRange,
) -> String {
    let signature = symbol_signature(context.content, range, name);
    if context.language_id == "go"
        && kind == "type"
        && !signature.starts_with("type ")
        && signature
            .split_whitespace()
            .next()
            .is_some_and(|first| first == name)
    {
        format!("type {signature}")
    } else {
        signature
    }
}

fn symbol_signature(content: &str, range: &SyntaxRange, fallback: &str) -> String {
    const MAX_SIGNATURE_LINES: usize = 8;
    const MAX_SIGNATURE_BYTES: usize = 512;

    let Some(source) = content.get(range.byte_start..range.byte_end) else {
        return fallback.to_owned();
    };
    let mut signature = String::new();
    let mut signature_lines = 0;
    for line in source.lines() {
        if line.split_whitespace().next().is_none() {
            continue;
        }
        signature_lines += 1;
        let budget_reached = append_compact_line(&mut signature, line, MAX_SIGNATURE_BYTES);
        if signature_looks_complete(&signature) || signature.len() >= MAX_SIGNATURE_BYTES {
            break;
        }
        if budget_reached || signature_lines >= MAX_SIGNATURE_LINES {
            break;
        }
    }

    if signature.is_empty() {
        return fallback.to_owned();
    }
    truncate_to_char_boundary(&mut signature, MAX_SIGNATURE_BYTES);
    signature
}

fn signature_looks_complete(signature: &str) -> bool {
    let trimmed = signature.trim_end();
    trimmed.ends_with('{') || trimmed.ends_with(';') || trimmed.ends_with(':')
}

fn append_compact_line(signature: &mut String, line: &str, max_bytes: usize) -> bool {
    if !signature.is_empty() && !push_char_within_budget(signature, ' ', max_bytes) {
        return true;
    }

    let mut first_word = true;
    for word in line.split_whitespace() {
        if first_word {
            first_word = false;
        } else if !push_char_within_budget(signature, ' ', max_bytes) {
            return true;
        }
        if !push_str_within_budget(signature, word, max_bytes) {
            return true;
        }
    }

    false
}

fn push_str_within_budget(signature: &mut String, value: &str, max_bytes: usize) -> bool {
    let remaining = max_bytes.saturating_sub(signature.len());
    if value.len() <= remaining {
        signature.push_str(value);
        return true;
    }

    for character in value.chars() {
        if !push_char_within_budget(signature, character, max_bytes) {
            return false;
        }
    }

    true
}

fn push_char_within_budget(signature: &mut String, character: char, max_bytes: usize) -> bool {
    if signature.len().saturating_add(character.len_utf8()) > max_bytes {
        return false;
    }
    signature.push(character);

    true
}

fn truncate_to_char_boundary(value: &mut String, max_bytes: usize) {
    if value.len() <= max_bytes {
        return;
    }
    let mut end = max_bytes;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    value.truncate(end);
}

pub(super) fn reference_record(
    context: &FileParseContext<'_>,
    name: &str,
    kind: &str,
    range: &SyntaxRange,
) -> Result<RepositoryCodeReferenceRecord, CodeIndexError> {
    Ok(RepositoryCodeReferenceRecord {
        repository_id: context.build.repository_id.clone(),
        reference_id: stable_id(
            "reference",
            [
                &context.build.repository_id,
                &context.build.source_scope,
                context.path,
                name,
                kind,
                &range.byte_start.to_string(),
                &range.byte_end.to_string(),
            ],
        ),
        source_scope: context.build.source_scope.clone(),
        file_id: context.file_id.to_owned(),
        path: context.path.to_owned(),
        name: name.to_owned(),
        kind: kind.to_owned(),
        target_symbol_snapshot_id: None,
        target_hint: Some(name.to_owned()),
        resolution_state: "unresolved".to_owned(),
        confidence_basis_points: 2_500,
        confidence_tier: "ambiguous".to_owned(),
        byte_range: RepositoryCodeRange::new("byte_range", range.byte_start, range.byte_end)
            .map_err(|error| CodeIndexError::InvalidInput(error.to_string()))?,
        line_range: RepositoryCodeRange::new("line_range", range.line_start, range.line_end)
            .map_err(|error| CodeIndexError::InvalidInput(error.to_string()))?,
    })
}

fn module_path(path: &str) -> String {
    strip_supported_extension(path).replace(['/', '\\'], "::")
}

fn doc_comment_before(
    content: &str,
    byte_start: usize,
    language_id: &str,
    symbol_kind: &str,
) -> Option<String> {
    doc_block_before(content, byte_start, language_id, symbol_kind)
        .or_else(|| line_doc_comment_before(content, byte_start, language_id))
}

const MAX_DOC_BLOCK_BYTES: usize = 4_096;
const MAX_DOC_BLOCK_LINES: usize = 64;
const MAX_TYPE_DOC_BLOCK_SCAN_BYTES: usize = 16_384;

fn doc_block_before(
    content: &str,
    byte_start: usize,
    language_id: &str,
    symbol_kind: &str,
) -> Option<String> {
    if !language_supports_doc_blocks(language_id) {
        return None;
    }
    let prefix = content.get(..byte_start)?;
    let scan_bytes = doc_block_scan_bytes(symbol_kind);
    let mut search_start = prefix.len().saturating_sub(scan_bytes);
    while !prefix.is_char_boundary(search_start) {
        search_start += 1;
    }
    let adjacent = prefix[search_start..].trim_end_matches(char::is_whitespace);
    if !adjacent.ends_with("*/") {
        return None;
    }

    let opening = adjacent.rfind("/*")?;
    let block = &adjacent[opening..];
    if block.len() > scan_bytes || !(block.starts_with("/**") || block.starts_with("/*!")) {
        return None;
    }
    let body = symbol_doc_block_body(block, language_id)?;

    normalize_doc_block(body)
}

fn doc_block_scan_bytes(symbol_kind: &str) -> usize {
    if matches!(
        symbol_kind,
        "class"
            | "enum"
            | "interface"
            | "record"
            | "struct"
            | "trait"
            | "type"
            | "type_alias"
            | "typedef"
            | "union"
    ) {
        MAX_TYPE_DOC_BLOCK_SCAN_BYTES
    } else {
        MAX_DOC_BLOCK_BYTES
    }
}

fn symbol_doc_block_body<'block>(block: &'block str, language_id: &str) -> Option<&'block str> {
    let is_outer = block.starts_with("/**");
    let is_supported_inner = block.starts_with("/*!") && matches!(language_id, "c" | "cpp");
    if !is_outer && !is_supported_inner {
        return None;
    }
    block.get(3..block.len().checked_sub(2)?)
}

fn language_supports_doc_blocks(language_id: &str) -> bool {
    matches!(
        language_id,
        "c" | "cpp"
            | "csharp"
            | "go"
            | "java"
            | "javascript"
            | "jsx"
            | "kotlin"
            | "php"
            | "rust"
            | "scala"
            | "swift"
            | "typescript"
            | "tsx"
    )
}

fn normalize_doc_block(body: &str) -> Option<String> {
    let mut lines = body
        .lines()
        .map(|line| {
            let line = line.trim_end_matches('\r').trim();
            line.strip_prefix('*')
                .map_or(line, |without_star| {
                    without_star.strip_prefix(' ').unwrap_or(without_star)
                })
                .trim_end()
        })
        .take(MAX_DOC_BLOCK_LINES)
        .collect::<Vec<_>>();
    while lines.first().is_some_and(|line| line.is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    if lines.is_empty() {
        return None;
    }
    let mut normalized = lines.join("\n");
    truncate_to_char_boundary(&mut normalized, MAX_DOC_BLOCK_BYTES);
    while normalized.ends_with('\n') {
        normalized.pop();
    }

    (!normalized.is_empty()).then_some(normalized)
}

fn line_doc_comment_before(content: &str, byte_start: usize, language_id: &str) -> Option<String> {
    let prefix = content.get(..byte_start)?;
    let previous_lines = prefix
        .rfind('\n')
        .map_or("", |current_line_start| &prefix[..current_line_start]);
    let mut comments = Vec::new();
    for line in previous_lines.lines().rev() {
        let trimmed = line.trim_end_matches('\r').trim();
        let text = doc_comment_text(trimmed, language_id);
        let Some(text) = text else {
            break;
        };
        comments.push(text.to_owned());
    }
    comments.reverse();
    (!comments.is_empty()).then(|| comments.join("\n"))
}

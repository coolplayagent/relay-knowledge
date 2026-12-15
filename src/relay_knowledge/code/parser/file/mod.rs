use crate::domain::CodeParseStatus;

use super::{
    chunks::{add_file_chunk, chunks_for_symbols},
    dependencies::{collect_dependencies, dependency_manifest_is_facts_only},
    imports::collect_imports,
    manual::collect_manual_nodes,
    records::records_from_captures,
    syntax::{extract_tag_captures_safely, parse_tree_safely},
    text::{count_lines, validate_text_content},
};

use crate::code::{
    CodeIndexError, SnapshotBuild, config_files, generated_detection,
    languages::detect_source_language, stable_content_hash, stable_id,
};

mod contracts;
mod feature_flag_projection;
mod framework_projection;
mod parse_status;
mod route_projection;
mod text_only;

pub(in crate::code::parser) use contracts::{
    FileParseContext, FileParseOutput, ReferenceDedupKey, SyntaxFileInput,
};

pub(in crate::code) fn parse_indexed_file(
    build: &mut SnapshotBuild,
    path: &str,
    bytes: &[u8],
) -> Result<(), CodeIndexError> {
    crate::domain::validate_code_language_filters(build.language_filters())
        .map_err(|error| CodeIndexError::InvalidInput(error.to_string()))?;
    let blob_hash = stable_content_hash(bytes);
    let file_id = stable_id(
        "file",
        [&build.repository_id, &build.source_scope, path, &blob_hash],
    );
    let language = detect_source_language(path, bytes);
    if std::path::Path::new(path).extension().is_none()
        && crate::code::language_metadata::language_id(path).is_none()
        && !build.language_filters().is_empty()
        && language.is_none_or(|spec| {
            !crate::domain::code_language_filter_groups(build.language_filters())
                .iter()
                .all(|group| group.contains(&spec.id))
        })
    {
        parse_status::record_file_status(
            build,
            parse_status::FileStatusInput {
                document: None,
                path,
                file_id: &file_id,
                language_id: language.map_or("unknown", |spec| spec.id),
                blob_hash: &blob_hash,
                byte_len: bytes.len(),
                line_count: count_lines(bytes),
                parse_status: CodeParseStatus::Excluded,
                is_generated: generated_detection::is_generated_file(path, bytes),
                degraded_reason: None,
            },
        );
        return Ok(());
    }
    let line_count = count_lines(bytes);
    let is_generated = generated_detection::is_generated_file(path, bytes);
    let (parse_status, degraded_reason, content) = validate_text_content(path, bytes, language)?;

    let Some(content) = content else {
        parse_status::record_file_status(
            build,
            parse_status::FileStatusInput {
                document: None,
                path,
                file_id: &file_id,
                language_id: language.map_or("unknown", |spec| spec.id),
                blob_hash: &blob_hash,
                byte_len: bytes.len(),
                line_count,
                parse_status,
                is_generated,
                degraded_reason,
            },
        );
        return Ok(());
    };
    let Some(language) = language else {
        parse_status::record_file_status(
            build,
            parse_status::FileStatusInput {
                document: None,
                path,
                file_id: &file_id,
                language_id: "unknown",
                blob_hash: &blob_hash,
                byte_len: bytes.len(),
                line_count,
                parse_status,
                is_generated,
                degraded_reason,
            },
        );
        if dependency_manifest_is_facts_only(path) {
            record_dependencies(build, path, &file_id, &content)?;
            return Ok(());
        }
        add_file_chunk(build, path, &file_id, "unknown", &content)?;
        record_dependencies(build, path, &file_id, &content)?;
        feature_flag_projection::record_feature_flags(
            build, path, &file_id, "unknown", &content, None, None,
        )?;
        return Ok(());
    };
    if parse_status == CodeParseStatus::TextOnly {
        parse_status::record_file_status(
            build,
            parse_status::FileStatusInput {
                // The lexical window may omit backlinks or end mid-link.
                // Reuse only the admitted, complete UTF-8 blob for OKF. A
                // missing projection invokes the lossless legacy read guard.
                document: if language.id == "markdown"
                    && bytes.len() <= crate::domain::IndexedRepositoryGraphInput::MAX_DOCUMENT_BYTES
                {
                    std::str::from_utf8(bytes).ok().map(|source| (source, None))
                } else {
                    None
                },
                path,
                file_id: &file_id,
                language_id: language.id,
                blob_hash: &blob_hash,
                byte_len: bytes.len(),
                line_count,
                parse_status,
                is_generated,
                degraded_reason,
            },
        );
        text_only::record_topic_symbols(build, path, &file_id, language.id, bytes)?;
        add_file_chunk(build, path, &file_id, language.id, &content)?;
        record_dependencies(build, path, &file_id, &content)?;
        feature_flag_projection::record_feature_flags(
            build,
            path,
            &file_id,
            language.id,
            &content,
            None,
            None,
        )?;
        route_projection::record_routes(build, path, &file_id, language.id, &content);
        return Ok(());
    }

    parse_syntax_file(
        build,
        SyntaxFileInput {
            path,
            file_id: &file_id,
            language,
            blob_hash: &blob_hash,
            byte_len: bytes.len(),
            line_count,
            is_generated,
            content: &content,
        },
    )
}

pub(in crate::code::parser) fn parse_syntax_file(
    build: &mut SnapshotBuild,
    input: SyntaxFileInput<'_>,
) -> Result<(), CodeIndexError> {
    let parsed = match parse_tree_safely(input.language, input.content) {
        Ok(parsed) => parsed,
        Err(error) => {
            return record_syntax_failure_fallback(build, &input, "parse", &error);
        }
    };
    let root = parsed.root_node();
    let captures = if input.language.id == "c" {
        Vec::new()
    } else {
        match extract_tag_captures_safely(input.language, root, input.content) {
            Ok(captures) => captures,
            Err(error) => {
                return record_syntax_failure_fallback(build, &input, "query", &error);
            }
        }
    };
    let context = FileParseContext {
        build,
        path: input.path,
        file_id: input.file_id,
        language_id: input.language.id,
        content: input.content,
    };
    let mut output = FileParseOutput::new();
    let (config_definitions, config_references) =
        config_files::structured_facts(input.path, input.language.id, input.content);
    records_from_captures(&context, captures, &mut output)?;
    collect_manual_nodes(
        &context,
        root,
        &config_definitions,
        &config_references,
        &mut output,
    )?;
    if input.language.id == "cpp" {
        super::type_ownership::normalize_cpp_symbols(&mut output.symbols);
    }
    super::type_ownership::extract(
        root,
        input.content,
        input.path,
        input.language.id,
        &mut output.symbols,
    )?;
    let mut embedded_imports = if input.language.id == "vue" {
        collect_vue_script_facts(build, &input, &mut output, root)?
    } else {
        Vec::new()
    };
    super::records::bind_call_receivers(
        root,
        input.content,
        input.language.id,
        &output.symbols,
        &mut output.references,
    )?;
    framework_projection::record_framework_graph(
        build,
        input.path,
        input.file_id,
        input.language.id,
        input.content,
        &output.symbols,
        root,
    )?;
    let mut imports = collect_imports(
        build,
        input.path,
        input.file_id,
        input.language.id,
        input.content,
        root,
    )?;
    imports.append(&mut embedded_imports);
    let chunks = chunks_for_symbols(
        build,
        input.path,
        input.file_id,
        input.language.id,
        input.content,
        &output.symbols,
    )?;
    let (parse_status, degraded_reason) = parse_status::syntax_parse_status(
        input.language.id,
        root,
        input.content,
        &output,
        &imports,
    );
    parse_status::record_file_status(
        build,
        parse_status::FileStatusInput {
            document: Some((input.content, Some(&parsed))),
            path: input.path,
            file_id: input.file_id,
            language_id: input.language.id,
            blob_hash: input.blob_hash,
            byte_len: input.byte_len,
            line_count: input.line_count,
            parse_status,
            is_generated: input.is_generated,
            degraded_reason,
        },
    );

    build.symbols.extend(output.symbols);
    build.references.extend(output.references);
    build.imports.extend(imports);
    record_dependencies(build, input.path, input.file_id, input.content)?;
    feature_flag_projection::record_feature_flags(
        build,
        input.path,
        input.file_id,
        input.language.id,
        input.content,
        Some(&config_definitions),
        Some(root),
    )?;
    build.chunks.extend(chunks);
    route_projection::record_routes(
        build,
        input.path,
        input.file_id,
        input.language.id,
        input.content,
    );

    Ok(())
}

fn collect_vue_script_facts(
    build: &mut SnapshotBuild,
    input: &SyntaxFileInput<'_>,
    output: &mut FileParseOutput,
    syntax_root: tree_sitter::Node<'_>,
) -> Result<Vec<crate::domain::CodeImportRecord>, CodeIndexError> {
    let Some((masked_content, typescript)) =
        super::frameworks::vue_script_mask(input.content, syntax_root)
    else {
        return Ok(Vec::new());
    };
    let embedded_language = crate::code::languages::detect_language(if typescript {
        "embedded.ts"
    } else {
        "embedded.js"
    })
    .ok_or_else(|| {
        CodeIndexError::InvalidInput("Vue embedded language is unavailable".to_owned())
    })?;
    let parsed = parse_tree_safely(embedded_language, &masked_content)?;
    let root = parsed.root_node();
    let captures = extract_tag_captures_safely(embedded_language, root, input.content)?;
    let context = FileParseContext {
        build,
        path: input.path,
        file_id: input.file_id,
        language_id: embedded_language.id,
        content: input.content,
    };
    let symbol_start = output.symbols.len();
    records_from_captures(&context, captures, output)?;
    collect_manual_nodes(&context, root, &[], &[], output)?;
    super::type_ownership::extract(
        root,
        input.content,
        input.path,
        embedded_language.id,
        &mut output.symbols[symbol_start..],
    )?;
    for symbol in &mut output.symbols[symbol_start..] {
        symbol.language_id = "vue".to_owned();
    }
    super::records::bind_call_receivers(
        root,
        input.content,
        embedded_language.id,
        &output.symbols,
        &mut output.references,
    )?;
    let imports = collect_imports(
        build,
        input.path,
        input.file_id,
        embedded_language.id,
        input.content,
        root,
    )?;
    let start = build.feature_flags.len();
    feature_flag_projection::record_feature_flags(
        build,
        input.path,
        input.file_id,
        embedded_language.id,
        input.content,
        Some(&[]),
        Some(root),
    )?;
    for row in &mut build.feature_flags[start..] {
        row.language_id = "vue".to_owned();
        row.metadata.source_format = "vue".to_owned();
    }
    Ok(imports)
}

fn record_syntax_failure_fallback(
    build: &mut SnapshotBuild,
    input: &SyntaxFileInput<'_>,
    stage: &str,
    error: &CodeIndexError,
) -> Result<(), CodeIndexError> {
    parse_status::record_tree_sitter_failure(build, input, stage, error);
    add_file_chunk(
        build,
        input.path,
        input.file_id,
        input.language.id,
        input.content,
    )?;
    record_dependencies(build, input.path, input.file_id, input.content)?;
    feature_flag_projection::record_feature_flags(
        build,
        input.path,
        input.file_id,
        input.language.id,
        input.content,
        None,
        None,
    )?;
    route_projection::record_routes(
        build,
        input.path,
        input.file_id,
        input.language.id,
        input.content,
    );
    Ok(())
}

fn record_dependencies(
    build: &mut SnapshotBuild,
    path: &str,
    file_id: &str,
    content: &str,
) -> Result<(), CodeIndexError> {
    let records = collect_dependencies(build, path, file_id, content)?;
    build.dependencies.extend(records);
    Ok(())
}

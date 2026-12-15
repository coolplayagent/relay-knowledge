use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use serde::{Deserialize, Serialize};
use serde_norway::Value;
use tree_sitter::{Node, Parser, Tree, TreeCursor};

use super::{
    IndexedRepositoryDocument, RepositoryGraphEdge, RepositoryGraphNode, normalize_repository_path,
};

const MAX_LABEL_CHARS: usize = 256;
const MAX_RESOURCE_BYTES: usize = 4_096;
const MAX_MARKDOWN_BODY_BYTES: usize = super::IndexedRepositoryGraphInput::MAX_DOCUMENT_BYTES;
pub(super) const MAX_CONCEPT_LINKS: usize = 256;
pub(super) const MAX_CONCEPT_SOURCES: usize = 256;
const MAX_REFERENCE_DEFINITIONS: usize = 1_024;
const MAX_REFERENCE_LABEL_CHARS: usize = 999;

#[derive(Debug, Default)]
struct MarkdownLinks {
    targets: BTreeSet<String>,
    truncated: bool,
}

impl MarkdownLinks {
    fn insert(&mut self, target: &str) -> bool {
        if self.targets.contains(target) {
            return false;
        }
        if self.targets.len() >= MAX_CONCEPT_LINKS {
            self.truncated = true;
            return true;
        }
        self.targets.insert(target.to_owned());
        false
    }
}

#[derive(Debug, Clone)]
pub(super) struct OkfConcept {
    pub path: String,
    pub title: String,
    pub details: BTreeMap<String, String>,
    pub sources: Vec<OkfSource>,
    pub links: Vec<String>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct OkfSource {
    pub(super) id: Option<String>,
    pub(super) resource: String,
    title: String,
    #[serde(skip)]
    pub(super) candidate_path: Option<String>,
    #[serde(skip)]
    pub(super) bundle_path_hint: bool,
}

impl OkfConcept {
    pub fn node(&self) -> RepositoryGraphNode {
        RepositoryGraphNode {
            id: concept_node_id(&self.path),
            kind: "okf_concept".to_owned(),
            label: truncate_label(&self.title),
            path: Some(self.path.clone()),
            resource: None,
            details: self.details.clone(),
        }
    }

    pub fn relationship_targets(&self) -> impl Iterator<Item = &str> {
        self.links.iter().map(String::as_str).chain(
            self.sources
                .iter()
                .filter_map(|source| source.candidate_path.as_deref()),
        )
    }
}

impl OkfSource {
    pub fn leaf_node(&self) -> RepositoryGraphNode {
        let kind = self.leaf_kind();
        let mut details = source_details(self.id.as_deref());
        if kind == "unresolved_source" {
            details.insert("resolution_state".to_owned(), "unresolved".to_owned());
            details.insert("target_hint".to_owned(), self.resource.clone());
        }
        RepositoryGraphNode {
            id: source_node_id(kind, &self.resource),
            kind: kind.to_owned(),
            label: truncate_label(&self.title),
            path: None,
            resource: Some(self.resource.clone()),
            details,
        }
    }

    pub fn edge_to_leaf(&self, concept: &OkfConcept) -> RepositoryGraphEdge {
        self.edge_to(concept, source_node_id(self.leaf_kind(), &self.resource))
    }

    pub fn edge_to_concept(&self, concept: &OkfConcept, target_path: &str) -> RepositoryGraphEdge {
        self.edge_to(concept, concept_node_id(target_path))
    }

    fn edge_to(&self, concept: &OkfConcept, target: String) -> RepositoryGraphEdge {
        let id = self.id.as_deref().unwrap_or_default();
        RepositoryGraphEdge {
            id: format!(
                "cites:{}:{}:{}:{}:{}:{}",
                concept.path.len(),
                concept.path,
                self.resource.len(),
                self.resource,
                id.len(),
                id
            ),
            kind: "cites_source".to_owned(),
            source: concept_node_id(&concept.path),
            target,
            label: "cites".to_owned(),
            details: source_details(self.id.as_deref()),
        }
    }

    fn leaf_kind(&self) -> &'static str {
        if self.bundle_path_hint {
            "unresolved_source"
        } else {
            "external_source"
        }
    }
}

/// Root-independent facts. Slash-prefixed targets bind to the requested
/// bundle root at read time, not to the root used during registration.
#[derive(Serialize, Deserialize)]
struct DocumentFacts {
    details: BTreeMap<String, String>,
    sources: Vec<OkfSource>,
    links: Vec<String>,
    truncated: bool,
}

pub(super) fn encode_document(content: &str, blocks: Option<&Tree>) -> Option<String> {
    // The larger Markdown body allowance must not also enlarge the YAML
    // parser's existing input window for documents with oversized headers.
    const MAX_INDEX_HEADER_BYTES: usize = 512 * 1024;
    if content.len() > MAX_INDEX_HEADER_BYTES
        && split_frontmatter(content)
            .is_some_and(|(header, _)| header.len() > MAX_INDEX_HEADER_BYTES)
    {
        return None;
    }
    let facts = extract_document(content, blocks);
    let encoded = serde_json::to_string(&facts).ok()?;
    (encoded.len() <= super::MAX_OKF_PROJECTION_BYTES).then_some(encoded)
}

pub(super) fn decode_concept(
    path: &str,
    root: &str,
    encoded: &str,
) -> Result<Option<OkfConcept>, super::DomainError> {
    let invalid = || {
        super::DomainError::invalid(
            "okf_projection",
            format!("invalid indexed OKF projection for '{path}', re-index the repository"),
        )
    };
    if encoded.len() > super::MAX_OKF_PROJECTION_BYTES {
        return Err(invalid());
    }
    let facts: Option<DocumentFacts> = serde_json::from_str(encoded).map_err(|_| invalid())?;
    let Some(facts) = facts else { return Ok(None) };
    if facts
        .details
        .get("type")
        .is_none_or(|kind| kind.trim().is_empty())
        || facts.links.len() > MAX_CONCEPT_LINKS
        || facts.sources.len() > MAX_CONCEPT_SOURCES
        || facts
            .links
            .iter()
            .any(|target| target.len() > MAX_RESOURCE_BYTES)
        || facts
            .sources
            .iter()
            .any(|source| source.resource.is_empty() || source.resource.len() > MAX_RESOURCE_BYTES)
    {
        return Err(invalid());
    }
    Ok(Some(bind_document(facts, path, root)))
}

pub(super) fn parse_concept(
    document: &IndexedRepositoryDocument,
    root: &str,
) -> Option<OkfConcept> {
    Some(bind_document(
        extract_document(&document.content, None)?,
        &document.path,
        root,
    ))
}

fn extract_document(content: &str, blocks: Option<&Tree>) -> Option<DocumentFacts> {
    let (frontmatter, body) = split_frontmatter(content)?;
    let frontmatter: Value = serde_norway::from_str(frontmatter).ok()?;
    let Value::Mapping(_) = frontmatter else {
        return None;
    };
    let concept_type = string_value(frontmatter.get("type")?)?;
    if concept_type.is_empty() {
        return None;
    }

    let mut details = BTreeMap::from([("type".to_owned(), concept_type)]);
    for key in ["title", "description", "status", "stale_after"] {
        if let Some(value) = frontmatter.get(key).and_then(scalar_value)
            && !value.is_empty()
        {
            details.insert(key.to_owned(), value);
        }
    }
    let (sources, sources_truncated) = parse_sources(&frontmatter);
    // Reuse the parser worker's block tree only when its metadata node
    // consumes exactly the same header. A second leading metadata block
    // could be interpreted differently when parsing the body on its own.
    let blocks = blocks.filter(|tree| {
        let root = tree.root_node();
        !root.has_error()
            && !body.starts_with("---")
            && !body.starts_with("+++")
            && root.named_child(0).is_some_and(|header| {
                header.kind() == "minus_metadata" && header.end_byte() == content.len() - body.len()
            })
    });
    let extracted_links = if let Some(blocks) = blocks {
        links_from_blocks(content, blocks)
    } else {
        markdown_links(body)
    };
    if extracted_links.truncated {
        details.insert("link_extraction_truncated".to_owned(), "true".to_owned());
    }
    if sources_truncated {
        details.insert("source_extraction_truncated".to_owned(), "true".to_owned());
    }
    Some(DocumentFacts {
        details,
        sources,
        links: extracted_links.targets.into_iter().collect(),
        truncated: extracted_links.truncated || sources_truncated,
    })
}

fn bind_document(mut facts: DocumentFacts, path: &str, root: &str) -> OkfConcept {
    let title = facts
        .details
        .get("title")
        .cloned()
        .unwrap_or_else(|| title_from_path(path));
    for source in &mut facts.sources {
        source.candidate_path = candidate_bundle_path(path, root, &source.resource);
        source.bundle_path_hint = has_bundle_path_syntax(&source.resource);
    }
    let mut links = facts
        .links
        .into_iter()
        .filter_map(|target| resolve_repository_relative_path(path, root, &target))
        .collect::<Vec<_>>();
    links.sort();
    links.dedup();
    OkfConcept {
        path: path.to_owned(),
        title,
        details: facts.details,
        sources: facts.sources,
        links,
        truncated: facts.truncated,
    }
}

pub(super) fn concept_link_edge(concept: &OkfConcept, target: &str) -> RepositoryGraphEdge {
    RepositoryGraphEdge {
        id: format!("link:{}:{target}", concept.path),
        kind: "concept_link".to_owned(),
        source: concept_node_id(&concept.path),
        target: concept_node_id(target),
        label: "links".to_owned(),
        details: BTreeMap::new(),
    }
}

fn split_frontmatter(content: &str) -> Option<(&str, &str)> {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let opening_end = content.find('\n')?;
    (content[..opening_end]
        .strip_suffix('\r')
        .unwrap_or(&content[..opening_end])
        == "---")
        .then_some(())?;

    let frontmatter_start = opening_end + 1;
    let mut line_start = frontmatter_start;
    loop {
        let next_newline = content[line_start..].find('\n');
        let line_end = next_newline
            .map(|offset| line_start + offset)
            .unwrap_or(content.len());
        let line = content[line_start..line_end]
            .strip_suffix('\r')
            .unwrap_or(&content[line_start..line_end]);
        if line == "---" {
            let body_start = next_newline.map_or(line_end, |_| line_end + 1);
            return Some((
                &content[frontmatter_start..line_start],
                &content[body_start..],
            ));
        }
        next_newline?;
        line_start = line_end + 1;
    }
}

fn parse_sources(frontmatter: &Value) -> (Vec<OkfSource>, bool) {
    let Some(Value::Sequence(sources)) = frontmatter.get("sources") else {
        return (Vec::new(), false);
    };
    let mut truncated = sources.len() > MAX_CONCEPT_SOURCES;
    let admitted = sources
        .iter()
        .take(MAX_CONCEPT_SOURCES)
        .filter_map(|source| {
            let resource = source.get("resource")?.as_str()?.trim();
            if resource.len() > MAX_RESOURCE_BYTES {
                truncated = true;
                return None;
            }
            parse_source(source, resource)
        })
        .collect();
    (admitted, truncated)
}

fn parse_source(source: &Value, resource: &str) -> Option<OkfSource> {
    if resource.is_empty() {
        return None;
    }
    let resource = resource.to_owned();
    let id = source
        .get("id")
        .and_then(string_value)
        .filter(|id| !id.is_empty() && id.chars().count() <= MAX_LABEL_CHARS);
    let title = source
        .get("title")
        .and_then(string_value)
        .filter(|title| !title.is_empty())
        .or_else(|| id.clone())
        .unwrap_or_else(|| resource.clone());
    Some(OkfSource {
        id,
        resource,
        title,
        candidate_path: None,
        bundle_path_hint: false,
    })
}

fn string_value(value: &Value) -> Option<String> {
    let Value::String(value) = value else {
        return None;
    };
    Some(value.trim().to_owned())
}

fn scalar_value(value: &Value) -> Option<String> {
    let value = match value {
        Value::String(value) => value.clone(),
        Value::Number(value) => value.to_string(),
        Value::Bool(value) => value.to_string(),
        _ => return None,
    };
    Some(value.trim().to_owned())
}

fn markdown_links(body: &str) -> MarkdownLinks {
    if body.len() > MAX_MARKDOWN_BODY_BYTES {
        return MarkdownLinks {
            truncated: true,
            ..MarkdownLinks::default()
        };
    }

    if !body.contains('[') {
        return MarkdownLinks::default();
    }
    let mut block_parser = Parser::new();
    if block_parser
        .set_language(&tree_sitter_md::LANGUAGE.into())
        .is_err()
    {
        return MarkdownLinks {
            truncated: true,
            ..MarkdownLinks::default()
        };
    }
    let Some(tree) = block_parser.parse(body, None) else {
        return MarkdownLinks {
            truncated: true,
            ..MarkdownLinks::default()
        };
    };
    links_from_blocks(body, &tree)
}

fn links_from_blocks(body: &str, tree: &Tree) -> MarkdownLinks {
    let mut links = MarkdownLinks::default();
    let definitions = reference_definitions(body, tree, &mut links.truncated);
    collect_document_inline_links(body, tree, &definitions, &mut links);
    links
}

fn reference_definitions(
    body: &str,
    tree: &Tree,
    truncated: &mut bool,
) -> BTreeMap<String, String> {
    let mut definitions = BTreeMap::new();
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        let is_definition = node.kind() == "link_reference_definition";
        if is_definition
            && let Some(label) = direct_named_child_of_kind(node, "link_label")
                .and_then(|label| normalized_reference_label(body, label, truncated))
            && let Some(target) = direct_named_child_of_kind(node, "link_destination")
                .and_then(|target| bounded_markdown_target(body, target, truncated))
            && !definitions.contains_key(&label)
        {
            if definitions.len() >= MAX_REFERENCE_DEFINITIONS {
                *truncated = true;
            } else {
                definitions.insert(label, target);
            }
        }
        if !advance_markdown_cursor(&mut cursor, !is_definition) {
            break;
        }
    }
    definitions
}

fn collect_document_inline_links(
    body: &str,
    tree: &Tree,
    definitions: &BTreeMap<String, String>,
    links: &mut MarkdownLinks,
) {
    let mut inline_parser = Parser::new();
    if inline_parser
        .set_language(&tree_sitter_md::INLINE_LANGUAGE.into())
        .is_err()
    {
        links.truncated = true;
        return;
    }

    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        let is_inline = matches!(node.kind(), "inline" | "pipe_table_cell");
        if is_inline {
            let Some(source) = body.get(node.byte_range()) else {
                links.truncated = true;
                return;
            };
            if !source.contains('[') {
                if !advance_markdown_cursor(&mut cursor, false) {
                    return;
                }
                continue;
            }
            let Some(inline_tree) = parse_markdown_inline(&mut inline_parser, source) else {
                links.truncated = true;
                return;
            };
            if collect_inline_links(source, inline_tree.root_node(), definitions, links) {
                return;
            }
        }
        if !advance_markdown_cursor(&mut cursor, !is_inline) {
            return;
        }
    }
}

/// A dollar immediately followed by a digit cannot close inline math.
/// When the grammar paired two numeric amounts, mask just those delimiters
/// and reparse the whole inline region once. This preserves byte offsets and
/// lets the grammar continue to exclude code, images and actual math.
pub(crate) fn parse_markdown_inline(parser: &mut Parser, source: &str) -> Option<Tree> {
    let tree = parser.parse(source, None)?;
    if !source.contains('$') {
        return Some(tree);
    }
    let bytes = source.as_bytes();
    let mut masked = None;
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        if node.kind() == "latex_block" {
            let span = node.byte_range();
            let delimiters = &bytes[span.clone()];
            if matches!(delimiters, [b'$', first, .., b'$'] if first.is_ascii_digit())
                && bytes.get(span.end).is_some_and(u8::is_ascii_digit)
                && !delimiters.ends_with(b"$$")
            {
                let buf = masked.get_or_insert_with(|| bytes.to_vec());
                buf[span.start] = b'x';
                buf[span.end - 1] = b'x';
            }
        }
        let descend = !matches!(
            node.kind(),
            "latex_block" | "image" | "code_span" | "inline_link"
        );
        if !advance_markdown_cursor(&mut cursor, descend) {
            break;
        }
    }
    drop(cursor);
    match masked {
        Some(bytes) => parser.parse(bytes, None),
        None => Some(tree),
    }
}

fn collect_inline_links(
    body: &str,
    root: Node<'_>,
    definitions: &BTreeMap<String, String>,
    links: &mut MarkdownLinks,
) -> bool {
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        let (target, descend) = match node.kind() {
            "inline_link" => (
                direct_named_child_of_kind(node, "link_destination")
                    .and_then(|target| bounded_markdown_target(body, target, &mut links.truncated)),
                false,
            ),
            "full_reference_link" => (
                direct_named_child_of_kind(node, "link_label")
                    .and_then(|label| normalized_reference_label(body, label, &mut links.truncated))
                    .and_then(|label| definitions.get(&label).cloned()),
                false,
            ),
            "collapsed_reference_link" | "shortcut_link" => (
                direct_named_child_of_kind(node, "link_text")
                    .and_then(|label| normalized_reference_label(body, label, &mut links.truncated))
                    .and_then(|label| definitions.get(&label).cloned()),
                false,
            ),
            "image" | "code_span" => (None, false),
            _ => (None, true),
        };
        if target.as_deref().is_some_and(|target| links.insert(target)) {
            return true;
        }
        if !advance_markdown_cursor(&mut cursor, descend) {
            return false;
        }
    }
}

fn direct_named_child_of_kind<'tree>(root: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    (0..root.named_child_count()).find_map(|index| {
        let child = root.named_child(u32::try_from(index).ok()?)?;
        (child.kind() == kind).then_some(child)
    })
}

fn bounded_markdown_target(body: &str, node: Node<'_>, truncated: &mut bool) -> Option<String> {
    let target = body.get(node.byte_range())?.trim();
    let target = target
        .strip_prefix('<')
        .and_then(|target| target.strip_suffix('>'))
        .unwrap_or(target)
        .trim();
    if target.is_empty() {
        return None;
    }
    if target.len() > MAX_RESOURCE_BYTES {
        *truncated = true;
        return None;
    }
    local_markdown_target(target)
}

/// Shared by code imports and concept links. Decode after splitting literal
/// query/fragment delimiters, then reject schemes and protocol-relative URLs
/// even when their delimiters were escaped or percent-encoded.
pub(crate) fn local_markdown_target(value: &str) -> Option<String> {
    let target = value.trim();
    let target = target
        .strip_prefix('<')
        .and_then(|text| text.strip_suffix('>'))
        .unwrap_or(target);
    let path = markdown_path_without_query_or_fragment(target).trim();
    if path.is_empty() || has_uri_scheme(path) || path.starts_with("//") {
        return None;
    }
    let path = decode_markdown_escapes(path);
    let path = percent_decode_path(&path).unwrap_or(path);
    (!path.contains('\0') && !has_uri_scheme(&path) && !path.starts_with("//")).then_some(path)
}

fn markdown_path_without_query_or_fragment(target: &str) -> &str {
    let mut escaped = false;
    for (index, character) in target.char_indices() {
        if escaped {
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if matches!(character, '?' | '#') {
            return &target[..index];
        }
    }
    target
}

fn decode_markdown_escapes(path: &str) -> String {
    if !path.as_bytes().contains(&b'\\') {
        return path.to_owned();
    }

    let mut decoded = String::with_capacity(path.len());
    let mut characters = path.chars().peekable();
    while let Some(character) = characters.next() {
        if character == '\\'
            && let Some(next) = characters.peek()
            && next.is_ascii_punctuation()
        {
            decoded.push(*next);
            characters.next();
        } else {
            decoded.push(character);
        }
    }
    decoded
}

fn percent_decode_path(path: &str) -> Option<String> {
    if !path.as_bytes().contains(&b'%') {
        return Some(path.to_owned());
    }

    let bytes = path.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && let Some(hex) = bytes.get(index + 1..index + 3)
            && let Some(byte) = decode_hex_pair(hex)
        {
            decoded.push(byte);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

fn decode_hex_pair(hex: &[u8]) -> Option<u8> {
    let [high, low] = hex else {
        return None;
    };
    Some(hex_value(*high)? << 4 | hex_value(*low)?)
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn normalized_reference_label(body: &str, node: Node<'_>, truncated: &mut bool) -> Option<String> {
    let label = body.get(node.byte_range())?.trim();
    let label = label
        .strip_prefix('[')
        .and_then(|label| label.strip_suffix(']'))
        .unwrap_or(label)
        .trim();
    if label.is_empty() || label.starts_with('^') {
        return None;
    }
    if label.chars().count() > MAX_REFERENCE_LABEL_CHARS || label.len() > MAX_RESOURCE_BYTES {
        *truncated = true;
        return None;
    }

    let label = decode_markdown_escapes(label);
    let mut normalized = String::with_capacity(label.len());
    for word in label.split_whitespace() {
        if !normalized.is_empty() {
            normalized.push(' ');
        }
        normalized.extend(word.chars().flat_map(char::to_lowercase));
    }
    (!normalized.is_empty()).then_some(normalized)
}

fn advance_markdown_cursor(cursor: &mut TreeCursor<'_>, descend: bool) -> bool {
    if descend && cursor.goto_first_child() {
        return true;
    }
    while !cursor.goto_next_sibling() {
        if !cursor.goto_parent() {
            return false;
        }
    }
    true
}

fn has_bundle_path_syntax(resource: &str) -> bool {
    let path = resource.split(['#', '?']).next().unwrap_or_default().trim();
    !path.is_empty()
        && !has_uri_scheme(path)
        && !path.starts_with("//")
        && (path.starts_with('/')
            || path.starts_with("./")
            || path.starts_with("../")
            || path.starts_with("references/")
            || Path::new(path).extension().is_some())
}

fn candidate_bundle_path(current: &str, root: &str, resource: &str) -> Option<String> {
    let path = resource.split(['#', '?']).next().unwrap_or_default();
    resolve_repository_relative_path(current, root, path)
}

fn resolve_repository_relative_path(current: &str, root: &str, path: &str) -> Option<String> {
    if path.is_empty() || has_uri_scheme(path) || path.starts_with("//") {
        return None;
    }
    let candidate = if let Some(relative) = path.strip_prefix('/') {
        join_path(root, relative)
    } else {
        let parent = Path::new(current).parent()?.to_string_lossy();
        join_path(&parent, path)
    };
    // The request has canonicalized the root. Avoid splitting and allocating
    // both paths a second time for every local link in the bundle.
    let normalized = if super::is_canonical_path(&candidate) {
        candidate
    } else {
        normalize_repository_path(&candidate)?
    };
    crate::domain::path_matches_filter(&normalized, root).then_some(normalized)
}

fn join_path(prefix: &str, suffix: &str) -> String {
    if prefix.is_empty() || prefix == "." {
        suffix.to_owned()
    } else {
        format!("{prefix}/{suffix}")
    }
}

fn has_uri_scheme(value: &str) -> bool {
    let Some((scheme, _)) = value.split_once(':') else {
        return false;
    };
    !scheme.is_empty()
        && scheme.chars().enumerate().all(|(index, character)| {
            if index == 0 {
                character.is_ascii_alphabetic()
            } else {
                character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
            }
        })
}

fn source_details(id: Option<&str>) -> BTreeMap<String, String> {
    id.map(|id| BTreeMap::from([("source_id".to_owned(), id.to_owned())]))
        .unwrap_or_default()
}

fn concept_node_id(path: &str) -> String {
    format!("okf-concept:{path}")
}

fn source_node_id(kind: &str, resource: &str) -> String {
    match kind {
        "unresolved_source" => format!("unresolved-source:{resource}"),
        _ => format!("external-source:{resource}"),
    }
}

fn title_from_path(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or(path)
        .replace('-', " ")
}

fn truncate_label(value: &str) -> String {
    value.chars().take(MAX_LABEL_CHARS).collect()
}

#[cfg(test)]
#[path = "okf_tests.rs"]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{CodeRepositorySelector, DomainError, path_matches_filter};

mod okf;
pub(crate) use okf::{local_markdown_target, parse_markdown_inline};

const MAX_GRAPH_PATH_BYTES: usize = 4096;
// Resolving many short relative links against a deep directory can produce
// much more data than the encoded input. Bound the retained relationship
// payload independently of the source-read and response budgets.
const MAX_RESOLVED_RELATIONSHIP_BYTES: usize = 32 * 1024 * 1024;

pub const REPOSITORY_GRAPH_DEFAULT_NODE_LIMIT: usize = 100;
pub const REPOSITORY_GRAPH_DEFAULT_EDGE_LIMIT: usize = 200;
pub const REPOSITORY_GRAPH_MAX_NODE_LIMIT: usize = 100;
pub const REPOSITORY_GRAPH_MAX_EDGE_LIMIT: usize = 200;
pub const REPOSITORY_GRAPH_MAX_DEPTH: u8 = 2;

/// Indexed, snapshot-bound text used to derive portable repository relationships.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedRepositoryDocument {
    pub path: String,
    pub language_id: String,
    pub content: String,
}

/// Old scopes retain their original bounded source-read path. New snapshots
/// store only root-independent facts and never mix snapshots in one response.
#[derive(Debug)]
pub enum IndexedRepositoryGraphInput {
    Documents(Vec<IndexedRepositoryDocument>),
    Projections(Vec<(String, String)>),
}

pub(crate) const MAX_OKF_PROJECTION_BYTES: usize = 256 * 1024;

/// Runs inside the existing parser worker with a per-file output ceiling.
/// SQL NULL means the original lossless source must be used. JSON null means
/// extraction completed and the file is not a concept.
pub(crate) fn index_okf_document(
    path: &str,
    content: &str,
    blocks: Option<&tree_sitter::Tree>,
) -> Option<String> {
    if reserved_okf_path(path) || !content.trim_start_matches('\u{feff}').starts_with("---") {
        return Some("null".into());
    }
    okf::encode_document(content, blocks)
}

/// Validated request for a bounded repository graph neighborhood.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepositoryGraphNeighborhoodRequest {
    pub repository: CodeRepositorySelector,
    pub focus_path: String,
    pub depth: u8,
    pub node_limit: usize,
    pub edge_limit: usize,
}

impl RepositoryGraphNeighborhoodRequest {
    pub fn new(
        repository: CodeRepositorySelector,
        focus_path: impl Into<String>,
        depth: u8,
        node_limit: usize,
        edge_limit: usize,
    ) -> Result<Self, DomainError> {
        let mut request = Self {
            repository,
            focus_path: focus_path.into(),
            depth,
            node_limit,
            edge_limit,
        };
        request.validate_limits()?;
        for filter in &mut request.repository.path_filters {
            if filter == "." || filter == "./" {
                *filter = ".".into();
            } else {
                *filter = normalize_repository_path(filter).ok_or_else(|| {
                    DomainError::invalid("path_filter", "invalid repository graph bundle root")
                })?;
            }
        }
        request.focus_path = normalize_repository_path(&request.focus_path).ok_or_else(|| {
            DomainError::invalid(
                "focus_path",
                "must be a normalized relative repository path",
            )
        })?;
        request.matching_root()?;
        Ok(request)
    }

    fn validate_limits(&self) -> Result<(), DomainError> {
        if self.focus_path.len() > MAX_GRAPH_PATH_BYTES
            || self.repository.path_filters.len() > IndexedRepositoryGraphInput::MAX_PATH_FILTERS
        {
            return Err(DomainError::invalid(
                "path_filter",
                "repository graph path budget exceeded",
            ));
        }
        if self.repository.path_filters.iter().any(|filter| {
            filter.len() > MAX_GRAPH_PATH_BYTES || filter.split('/').any(|part| part == "..")
        }) {
            return Err(DomainError::invalid(
                "path_filter",
                "invalid repository graph bundle root",
            ));
        }
        if !(1..=REPOSITORY_GRAPH_MAX_DEPTH).contains(&self.depth) {
            return Err(DomainError::invalid(
                "depth",
                format!("must be between 1 and {REPOSITORY_GRAPH_MAX_DEPTH}"),
            ));
        }
        if !(1..=REPOSITORY_GRAPH_MAX_NODE_LIMIT).contains(&self.node_limit) {
            return Err(DomainError::invalid(
                "node_limit",
                format!("must be between 1 and {REPOSITORY_GRAPH_MAX_NODE_LIMIT}"),
            ));
        }
        if !(1..=REPOSITORY_GRAPH_MAX_EDGE_LIMIT).contains(&self.edge_limit) {
            return Err(DomainError::invalid(
                "edge_limit",
                format!("must be between 1 and {REPOSITORY_GRAPH_MAX_EDGE_LIMIT}"),
            ));
        }
        if self
            .repository
            .language_filters
            .iter()
            .any(|value| value != "markdown")
        {
            return Err(DomainError::invalid(
                "language_filter",
                "repository graph neighborhoods only accept markdown",
            ));
        }
        Ok(())
    }

    fn matching_root(&self) -> Result<&str, DomainError> {
        if !is_canonical_path(&self.focus_path)
            || self
                .repository
                .path_filters
                .iter()
                .any(|root| root != "." && !is_canonical_path(root))
        {
            return Err(DomainError::invalid(
                "path_filter",
                "expected normalized repository graph paths",
            ));
        }
        // Canonical roots containing a single focus are nested. The longest
        // matching prefix wins, including a one-character root over ".".
        self.repository
            .path_filters
            .iter()
            .map(String::as_str)
            .filter(|root| path_matches_filter(&self.focus_path, root))
            .max_by_key(|root| if *root == "." { 0 } else { root.len() })
            .ok_or_else(|| {
                DomainError::invalid(
                    "focus_path",
                    "must be inside an explicit repository path filter",
                )
            })
    }

    /// Public fields and deserialization allow callers to bypass the constructor.
    /// Revalidate before storage access and before any traversal allocation.
    pub(crate) fn bundle_root(&self) -> Result<&str, DomainError> {
        self.validate_limits()?;
        self.matching_root()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepositoryGraphNode {
    pub id: String,
    pub kind: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub details: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepositoryGraphEdge {
    pub id: String,
    pub kind: String,
    pub source: String,
    pub target: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub details: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepositoryGraphNeighborhood {
    pub nodes: Vec<RepositoryGraphNode>,
    pub edges: Vec<RepositoryGraphEdge>,
    pub truncated: bool,
}

struct ConceptSelection {
    paths: BTreeMap<String, u8>,
    truncated: bool,
}

struct NodeAssembly {
    nodes: Vec<RepositoryGraphNode>,
    concept_paths: BTreeSet<String>,
    leaf_resources: BTreeSet<String>,
    truncated: bool,
}

#[derive(Clone, Copy)]
enum EdgeCandidate<'a> {
    SourceConcept {
        concept: &'a okf::OkfConcept,
        source: &'a okf::OkfSource,
        target: &'a str,
    },
    SourceLeaf {
        concept: &'a okf::OkfConcept,
        source: &'a okf::OkfSource,
    },
    ConceptLink {
        concept: &'a okf::OkfConcept,
        target: &'a str,
    },
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum EdgeCandidateKey<'a> {
    Source {
        concept_path: &'a str,
        resource: &'a str,
        source_id: Option<&'a str>,
    },
    Link {
        concept_path: &'a str,
        target: &'a str,
    },
}

/// Projects OKF v0.2 concepts from indexed Markdown without reading the live worktree.
pub fn project_okf_neighborhood(
    documents: &[IndexedRepositoryDocument],
    request: &RepositoryGraphNeighborhoodRequest,
) -> Result<RepositoryGraphNeighborhood, DomainError> {
    let root = request.bundle_root()?;
    let mut bundle = ConceptBundle::default();
    for document in documents {
        if document.language_id == "markdown"
            && bundle.admits(&document.path, root)?
            && let Some(concept) = okf::parse_concept(document, root)
        {
            bundle.insert(concept)?;
        }
    }
    assemble_neighborhood(bundle.concepts, request)
}

impl IndexedRepositoryGraphInput {
    pub(crate) const MAX_PATH_FILTERS: usize = 256;
    pub(crate) const MAX_DOCUMENT_FILES: usize = 2_048;
    pub(crate) const MAX_DOCUMENT_BYTES: usize = 8 * 1_024 * 1_024;

    pub(crate) fn source_summary(&self) -> (&'static str, usize) {
        match self {
            Self::Documents(documents) => ("indexed_markdown", documents.len()),
            Self::Projections(rows) => ("indexed_okf_v1", rows.len()),
        }
    }

    pub(crate) fn project(
        self,
        request: &RepositoryGraphNeighborhoodRequest,
    ) -> Result<RepositoryGraphNeighborhood, DomainError> {
        match self {
            Self::Documents(documents) => project_okf_neighborhood(&documents, request),
            Self::Projections(rows) => {
                let root = request.bundle_root()?;
                let mut bundle = ConceptBundle::default();
                for (path, encoded) in rows {
                    if bundle.admits(&path, root)?
                        && let Some(concept) = okf::decode_concept(&path, root, &encoded)?
                    {
                        bundle.insert(concept)?;
                    }
                }
                assemble_neighborhood(bundle.concepts, request)
            }
        }
    }
}

#[derive(Default)]
struct ConceptBundle {
    concepts: BTreeMap<String, okf::OkfConcept>,
    relationship_bytes: usize,
}

impl ConceptBundle {
    fn admits(&self, path: &str, root: &str) -> Result<bool, DomainError> {
        if path.len() > MAX_GRAPH_PATH_BYTES {
            return Err(DomainError::invalid(
                "path",
                "indexed graph path exceeds 4096 bytes",
            ));
        }
        if reserved_okf_path(path) || !is_canonical_path(path) || !path_matches_filter(path, root) {
            return Ok(false);
        }
        if self.concepts.contains_key(path) {
            return Err(DomainError::invalid(
                "path",
                "duplicate indexed graph concept",
            ));
        }
        Ok(true)
    }

    fn insert(&mut self, concept: okf::OkfConcept) -> Result<(), DomainError> {
        for target in concept.relationship_targets() {
            self.relationship_bytes = self
                .relationship_bytes
                .saturating_add(size_of::<String>() + target.len());
            if self.relationship_bytes > MAX_RESOLVED_RELATIONSHIP_BYTES {
                return Err(DomainError::invalid(
                    "path_filter",
                    "resolved graph relationship byte budget exhausted, narrow the bundle path",
                ));
            }
        }
        self.concepts.insert(concept.path.clone(), concept);
        Ok(())
    }
}

fn assemble_neighborhood(
    concepts: BTreeMap<String, okf::OkfConcept>,
    request: &RepositoryGraphNeighborhoodRequest,
) -> Result<RepositoryGraphNeighborhood, DomainError> {
    if !concepts.contains_key(&request.focus_path) {
        return Err(DomainError::invalid(
            "focus_path",
            "does not identify an indexed OKF concept",
        ));
    }

    // Reserve a real connecting edge per additional node. Merely truncating
    // the sorted edge list can otherwise leave the focus completely isolated.
    let node_limit = request.node_limit.min(request.edge_limit.saturating_add(1));
    let selected = selected_concepts(&concepts, &request.focus_path, request.depth, node_limit);
    let source_truncated = concepts.values().any(|concept| concept.truncated);
    let nodes = assemble_nodes(&concepts, &selected, node_limit);
    let (edges, edges_truncated) = assemble_edges(
        &concepts,
        &nodes.concept_paths,
        &nodes.leaf_resources,
        &selected.paths,
        request.edge_limit,
    );

    Ok(RepositoryGraphNeighborhood {
        truncated: source_truncated || selected.truncated || nodes.truncated || edges_truncated,
        nodes: nodes.nodes,
        edges,
    })
}

fn selected_concepts(
    concepts: &BTreeMap<String, okf::OkfConcept>,
    focus: &str,
    depth: u8,
    limit: usize,
) -> ConceptSelection {
    let mut paths = BTreeMap::from([(focus.to_owned(), 0_u8)]);
    let mut frontier = BTreeSet::from([focus.to_owned()]);
    let mut truncated = false;
    for distance in 1..=depth {
        let remaining = limit.saturating_sub(paths.len());
        let candidate_capacity = remaining.saturating_add(1);
        let mut candidates = BTreeSet::new();
        for (source_path, concept) in concepts {
            for target in concept.relationship_targets() {
                let candidate = if frontier.contains(source_path)
                    && !paths.contains_key(target)
                    && concepts.contains_key(target)
                {
                    Some(target)
                } else if frontier.contains(target) && !paths.contains_key(source_path) {
                    Some(source_path.as_str())
                } else {
                    None
                };
                if let Some(candidate) = candidate {
                    truncated |= insert_bounded_set(
                        &mut candidates,
                        candidate.to_owned(),
                        candidate_capacity,
                    );
                }
            }
        }
        if candidates.len() > remaining {
            truncated = true;
            candidates.pop_last();
        }
        if candidates.is_empty() {
            break;
        }
        for path in &candidates {
            paths.insert(path.clone(), distance);
        }
        frontier = candidates;
    }
    ConceptSelection { paths, truncated }
}

fn assemble_nodes(
    concepts: &BTreeMap<String, okf::OkfConcept>,
    selected: &ConceptSelection,
    node_limit: usize,
) -> NodeAssembly {
    let mut nodes = Vec::with_capacity(node_limit);
    let mut concept_paths = BTreeSet::new();
    let mut leaf_resources = BTreeSet::new();
    let mut truncated = false;
    let max_distance = selected
        .paths
        .values()
        .copied()
        .max()
        .unwrap_or_default()
        .saturating_add(1);

    for distance in 0..=max_distance {
        for (path, candidate_distance) in &selected.paths {
            if *candidate_distance != distance {
                continue;
            }
            if nodes.len() >= node_limit {
                truncated = true;
                continue;
            }
            let mut node = concepts[path].node();
            node.details
                .insert("hop_distance".to_owned(), distance.to_string());
            nodes.push(node);
            concept_paths.insert(path.clone());
        }
        if distance == 0 {
            continue;
        }

        let remaining = node_limit.saturating_sub(nodes.len());
        let candidate_capacity = remaining.saturating_add(1);
        let mut candidates = BTreeMap::<(bool, &str), &okf::OkfSource>::new();
        for path in &concept_paths {
            if selected.paths[path].saturating_add(1) != distance {
                continue;
            }
            for source in &concepts[path].sources {
                let targets_concept = source
                    .candidate_path
                    .as_ref()
                    .is_some_and(|target| concepts.contains_key(target));
                if targets_concept || leaf_resources.contains(source.resource.as_str()) {
                    continue;
                }
                truncated |= insert_bounded_map(
                    &mut candidates,
                    (source.bundle_path_hint, source.resource.as_str()),
                    source,
                    candidate_capacity,
                );
            }
        }
        if candidates.len() > remaining {
            truncated = true;
            candidates.pop_last();
        }
        for source in candidates.into_values() {
            let mut node = source.leaf_node();
            node.details
                .insert("hop_distance".to_owned(), distance.to_string());
            nodes.push(node);
            leaf_resources.insert(source.resource.clone());
        }
    }

    NodeAssembly {
        nodes,
        concept_paths,
        leaf_resources,
        truncated,
    }
}

fn assemble_edges(
    concepts: &BTreeMap<String, okf::OkfConcept>,
    concept_paths: &BTreeSet<String>,
    leaf_resources: &BTreeSet<String>,
    distances: &BTreeMap<String, u8>,
    edge_limit: usize,
) -> (Vec<RepositoryGraphEdge>, bool) {
    let mut pool = EdgePool {
        limit: edge_limit,
        parents: BTreeMap::new(),
        extras: BTreeMap::new(),
        truncated: false,
    };
    for path in concept_paths {
        let concept = &concepts[path];
        for source in &concept.sources {
            let candidate = if let Some(target) = source
                .candidate_path
                .as_deref()
                .filter(|target| concepts.contains_key(*target))
            {
                concept_paths
                    .contains(target)
                    .then_some(EdgeCandidate::SourceConcept {
                        concept,
                        source,
                        target,
                    })
            } else {
                leaf_resources
                    .contains(source.resource.as_str())
                    .then_some(EdgeCandidate::SourceLeaf { concept, source })
            };
            if let Some(candidate) = candidate {
                pool.consider(
                    distances,
                    EdgeCandidateKey::Source {
                        concept_path: &concept.path,
                        resource: &source.resource,
                        source_id: source.id.as_deref(),
                    },
                    candidate,
                );
            }
        }
        for target in &concept.links {
            if concept_paths.contains(target) {
                pool.consider(
                    distances,
                    EdgeCandidateKey::Link {
                        concept_path: &concept.path,
                        target,
                    },
                    EdgeCandidate::ConceptLink { concept, target },
                );
            }
        }
    }
    let mut retained = pool
        .parents
        .into_values()
        .map(|(_, key, candidate)| (key, candidate))
        .collect::<BTreeMap<_, _>>();
    debug_assert_eq!(
        retained.len() + 1,
        concept_paths.len() + leaf_resources.len()
    );
    for (key, candidate) in pool.extras {
        if retained.contains_key(&key) {
            continue;
        }
        if retained.len() == edge_limit {
            pool.truncated = true;
            break;
        }
        retained.insert(key, candidate);
    }
    let mut edges = retained
        .into_values()
        .map(|candidate| match candidate {
            EdgeCandidate::SourceConcept {
                concept,
                source,
                target,
            } => source.edge_to_concept(concept, target),
            EdgeCandidate::SourceLeaf { concept, source } => source.edge_to_leaf(concept),
            EdgeCandidate::ConceptLink { concept, target } => {
                okf::concept_link_edge(concept, target)
            }
        })
        .collect::<Vec<_>>();
    edges.sort_by(|left, right| left.id.cmp(&right.id));
    (edges, pool.truncated)
}

/// Keep only one shortest-path witness per node plus an edge-budget-sized
/// ordered sample of optional edges, even for a dense induced graph.
struct EdgePool<'a> {
    limit: usize,
    parents: BTreeMap<(bool, &'a str), (u8, EdgeCandidateKey<'a>, EdgeCandidate<'a>)>,
    extras: BTreeMap<EdgeCandidateKey<'a>, EdgeCandidate<'a>>,
    truncated: bool,
}

impl<'a> EdgePool<'a> {
    fn consider(
        &mut self,
        distances: &BTreeMap<String, u8>,
        key: EdgeCandidateKey<'a>,
        candidate: EdgeCandidate<'a>,
    ) {
        self.truncated |= insert_bounded_map(&mut self.extras, key, candidate, self.limit);
        // Traverse either direction, retaining the authored direction on output.
        let (child, distance) = match candidate {
            EdgeCandidate::SourceLeaf { concept, source } => (
                (true, source.resource.as_str()),
                distances[&concept.path] + 1,
            ),
            EdgeCandidate::SourceConcept {
                concept, target, ..
            }
            | EdgeCandidate::ConceptLink { concept, target } => {
                let from = distances[&concept.path];
                let to = distances[target];
                match from.cmp(&to) {
                    std::cmp::Ordering::Less => ((false, target), to),
                    std::cmp::Ordering::Greater => ((false, concept.path.as_str()), from),
                    std::cmp::Ordering::Equal => return,
                }
            }
        };
        let parent = self
            .parents
            .entry(child)
            .or_insert((distance, key, candidate));
        if (distance, key) < (parent.0, parent.1) {
            *parent = (distance, key, candidate);
        }
    }
}

fn insert_bounded_set<T: Ord>(set: &mut BTreeSet<T>, value: T, capacity: usize) -> bool {
    if !set.insert(value) || set.len() <= capacity {
        return false;
    }
    set.pop_last();
    true
}

fn insert_bounded_map<K: Ord, V>(
    map: &mut BTreeMap<K, V>,
    key: K,
    value: V,
    capacity: usize,
) -> bool {
    if map.contains_key(&key) {
        return false;
    }
    map.insert(key, value);
    if map.len() <= capacity {
        return false;
    }
    map.pop_last();
    true
}

fn is_canonical_path(path: &str) -> bool {
    !path.contains(['\0', '\\']) && !path.split('/').any(|part| matches!(part, "" | "." | ".."))
}

fn reserved_okf_path(path: &str) -> bool {
    path.rsplit('/')
        .next()
        .is_some_and(|name| matches!(name, "index.md" | "log.md"))
}

pub(super) fn normalize_repository_path(path: &str) -> Option<String> {
    if path.is_empty() || path.starts_with('/') || path.contains('\0') || path.contains('\\') {
        return None;
    }
    let mut components = Vec::new();
    for component in path.split('/') {
        match component {
            "" | "." => {}
            ".." => {
                components.pop()?;
            }
            value => components.push(value),
        }
    }
    (!components.is_empty()).then(|| components.join("/"))
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

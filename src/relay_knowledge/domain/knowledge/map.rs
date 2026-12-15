use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::{
    DomainError, SourceScope,
    error::required_text,
    map_directory::{DirectoryUpdateRule, RepositoryMapDirectory, RepositoryMapType},
};

pub(crate) const BUSINESS_GLOSSARY_RELATIVE_PATH: &str =
    "knowledge/glossary/business-glossary.yaml";
pub(crate) const LEGACY_BUSINESS_GLOSSARY_RELATIVE_PATH: &str = ".knowledge/business-glossary.yaml";

const SOFTWARE_MODEL_TOPIC_ID: &str = "software-model";
const SOFTWARE_MODEL_SOURCE_ID: &str = "repository-software-model";
const SOFTWARE_MODEL_SOURCE_URI: &str = ".";
const SOFTWARE_MODEL_SOURCE_SCOPE: &str = "repo";
const BUSINESS_KNOWLEDGE_TOPIC_ID: &str = "business-knowledge";
pub(crate) const BUSINESS_KNOWLEDGE_SOURCE_ID: &str = "repository-business-glossary";
pub(crate) const BUSINESS_GLOSSARY_FILE_NAME: &str = "business-glossary.yaml";
const BUSINESS_KNOWLEDGE_SOURCE_SCOPE: &str = "repo";

/// Assembled inline map used by domain workflows and API responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeMap {
    pub schema_version: u16,
    pub map_version: u64,
    pub updated_at: String,
    #[serde(default)]
    pub topics: Vec<KnowledgeMapTopic>,
    #[serde(default)]
    pub sources: Vec<KnowledgeMapSource>,
    #[serde(default)]
    pub routes: Vec<KnowledgeMapRoute>,
    #[serde(default)]
    pub history: Vec<KnowledgeMapHistoryEntry>,
}

impl KnowledgeMap {
    /// Schema identity for the assembled, inline map representation.
    pub const SCHEMA_VERSION: u16 = 1;

    /// Creates the default shared contract with software and authored business routes.
    pub fn initial(updated_at: String) -> Self {
        let mut map = Self {
            schema_version: Self::SCHEMA_VERSION,
            map_version: 1,
            updated_at,
            topics: Vec::new(),
            sources: Vec::new(),
            routes: Vec::new(),
            history: vec![KnowledgeMapHistoryEntry {
                version: 1,
                action: "init".to_owned(),
                actor: "cli".to_owned(),
                summary: "Created knowledge map with repository software-model route.".to_owned(),
            }],
        };
        map.ensure_software_model_route()
            .expect("built-in software-model route must remain valid");
        map.ensure_business_knowledge_route()
            .expect("built-in business-knowledge route must remain valid");
        map
    }

    /// Creates an empty map state used by the CodeSpec directory contract.
    pub(crate) fn empty(updated_at: String) -> Self {
        Self {
            schema_version: Self::SCHEMA_VERSION,
            map_version: 1,
            updated_at,
            topics: Vec::new(),
            sources: Vec::new(),
            routes: Vec::new(),
            history: vec![KnowledgeMapHistoryEntry {
                version: 1,
                action: "init".to_owned(),
                actor: "cli".to_owned(),
                summary: "Created CodeSpec repository map contract.".to_owned(),
            }],
        }
    }

    /// Ensures the stable repository entry used to discover code-derived software models.
    pub fn ensure_software_model_route(&mut self) -> Result<bool, DomainError> {
        let changed = self.ensure_software_model_route_state()?;
        self.validate()?;
        Ok(changed)
    }

    fn ensure_software_model_route_state(&mut self) -> Result<bool, DomainError> {
        if let Some(source) = self
            .sources
            .iter()
            .find(|source| source.id == SOFTWARE_MODEL_SOURCE_ID)
        {
            validate_software_model_source(source)?;
            return self.ensure_route_contains(SOFTWARE_MODEL_TOPIC_ID, SOFTWARE_MODEL_SOURCE_ID);
        }

        if !self
            .topics
            .iter()
            .any(|topic| topic.id == SOFTWARE_MODEL_TOPIC_ID)
        {
            self.topics.push(KnowledgeMapTopic::new(
                SOFTWARE_MODEL_TOPIC_ID.to_owned(),
                "Whole-software model".to_owned(),
                "Code-map-backed architecture, build, deployment, dependency, configuration, and design knowledge."
                    .to_owned(),
            )?);
        }
        self.add_source_state(KnowledgeMapSource::new(
            SOFTWARE_MODEL_SOURCE_ID.to_owned(),
            SOFTWARE_MODEL_TOPIC_ID.to_owned(),
            KnowledgeMapSourceKind::Repo,
            SOFTWARE_MODEL_SOURCE_URI.to_owned(),
            Some(SOFTWARE_MODEL_SOURCE_SCOPE.to_owned()),
            Some(
                "Primary repository code map; consume snapshot-bound repo software and repo view projections with freshness and evidence."
                    .to_owned(),
            ),
        )?)?;
        Ok(true)
    }

    /// Ensures the stable authored repository glossary route.
    pub fn ensure_business_knowledge_route(&mut self) -> Result<bool, DomainError> {
        let changed = self.ensure_business_knowledge_route_state()?;
        self.validate()?;
        Ok(changed)
    }

    fn ensure_business_knowledge_route_state(&mut self) -> Result<bool, DomainError> {
        if let Some(source) = self
            .sources
            .iter()
            .find(|source| source.id == BUSINESS_KNOWLEDGE_SOURCE_ID)
        {
            validate_business_knowledge_source(source)?;
            return self
                .ensure_route_contains(BUSINESS_KNOWLEDGE_TOPIC_ID, BUSINESS_KNOWLEDGE_SOURCE_ID);
        }
        if !self
            .topics
            .iter()
            .any(|topic| topic.id == BUSINESS_KNOWLEDGE_TOPIC_ID)
        {
            self.topics.push(KnowledgeMapTopic::new(
                BUSINESS_KNOWLEDGE_TOPIC_ID.to_owned(),
                "Business knowledge".to_owned(),
                "Version-controlled business domains, terminology, aliases, semantics, and technical mappings."
                    .to_owned(),
            )?);
        }
        self.add_source_state(KnowledgeMapSource::new(
            BUSINESS_KNOWLEDGE_SOURCE_ID.to_owned(),
            BUSINESS_KNOWLEDGE_TOPIC_ID.to_owned(),
            KnowledgeMapSourceKind::File,
            BUSINESS_GLOSSARY_RELATIVE_PATH.to_owned(),
            Some(BUSINESS_KNOWLEDGE_SOURCE_SCOPE.to_owned()),
            Some(
                "Authored business glossary projected by the repository index writer at an immutable commit."
                    .to_owned(),
            ),
        )?)?;
        Ok(true)
    }

    /// Repairs both reserved repository routes before enforcing the complete map invariants.
    pub(crate) fn ensure_reserved_repository_routes(
        &mut self,
    ) -> Result<(bool, bool), DomainError> {
        let software_changed = self.ensure_software_model_route_state()?;
        let business_changed = self.ensure_business_knowledge_route_state()?;
        self.validate()?;
        Ok((software_changed, business_changed))
    }

    pub(crate) fn ensure_reserved_repository_routes_snapshot(
        &mut self,
        omitted_through: u64,
    ) -> Result<(bool, bool), DomainError> {
        let software_changed = self.ensure_software_model_route_state()?;
        let business_changed = self.ensure_business_knowledge_route_state()?;
        self.validate_snapshot(omitted_through)?;
        Ok((software_changed, business_changed))
    }

    /// Validates the cross-reference invariants that keep the map navigable.
    pub fn validate(&self) -> Result<(), DomainError> {
        self.validate_state()?;
        Self::validate_glossary_layout(&self.sources, &[])?;
        self.validate_history(0)
    }

    /// An assembled shard cannot authorize a path by itself. Bind the reserved
    /// source to the owning directory before reading it or publishing a manifest.
    pub(crate) fn validate_glossary_layout<'a>(
        sources: &'a [KnowledgeMapSource],
        directories: &[RepositoryMapDirectory],
    ) -> Result<Option<&'a str>, DomainError> {
        let Some(source) = sources
            .iter()
            .find(|source| source.id == BUSINESS_KNOWLEDGE_SOURCE_ID)
        else {
            return Ok(None);
        };
        validate_business_knowledge_source(source)?;
        let bundle = RepositoryMapType::Knowledge.uses_bundle_directories(directories);
        let authorized = if bundle {
            directories.iter().any(|entry| {
                entry.update_rule == DirectoryUpdateRule::Reviewed
                    && source
                        .uri
                        .starts_with(&format!("knowledge/{}/", entry.directory))
            })
        } else {
            source.uri == BUSINESS_GLOSSARY_RELATIVE_PATH
        };
        if !authorized {
            return Err(DomainError::invalid(
                "sources",
                format!(
                    "reserved source '{BUSINESS_KNOWLEDGE_SOURCE_ID}' must use uri '{BUSINESS_GLOSSARY_RELATIVE_PATH}' or a reviewed bundle directory's business glossary"
                ),
            ));
        }
        Ok(Some(&source.uri))
    }

    /// Validates a snapshot whose older history precedes an omission checkpoint.
    pub(crate) fn validate_snapshot(&self, omitted_through: u64) -> Result<(), DomainError> {
        self.validate_state()?;
        self.validate_history(omitted_through)
    }

    /// Requires the two stable repository entry points without excluding ordinary sources.
    pub(crate) fn validate_reserved_repository_routes(&self) -> Result<(), DomainError> {
        let software_source = self
            .sources
            .iter()
            .find(|source| source.id == SOFTWARE_MODEL_SOURCE_ID)
            .ok_or_else(|| {
                DomainError::invalid(
                    "sources",
                    format!("required reserved source '{SOFTWARE_MODEL_SOURCE_ID}' is missing"),
                )
            })?;
        validate_software_model_source(software_source)?;
        validate_reserved_route(
            &self.routes,
            SOFTWARE_MODEL_TOPIC_ID,
            SOFTWARE_MODEL_SOURCE_ID,
        )?;

        let business_source = self
            .sources
            .iter()
            .find(|source| source.id == BUSINESS_KNOWLEDGE_SOURCE_ID)
            .ok_or_else(|| {
                DomainError::invalid(
                    "sources",
                    format!("required reserved source '{BUSINESS_KNOWLEDGE_SOURCE_ID}' is missing"),
                )
            })?;
        validate_business_knowledge_source(business_source)?;
        validate_reserved_route(
            &self.routes,
            BUSINESS_KNOWLEDGE_TOPIC_ID,
            BUSINESS_KNOWLEDGE_SOURCE_ID,
        )
    }

    fn validate_state(&self) -> Result<(), DomainError> {
        if self.schema_version != Self::SCHEMA_VERSION {
            return Err(DomainError::invalid(
                "schema_version",
                format!("must be {}", Self::SCHEMA_VERSION),
            ));
        }
        if self.map_version == 0 {
            return Err(DomainError::invalid(
                "map_version",
                "must be greater than zero",
            ));
        }

        let mut topic_ids = HashSet::new();
        let mut folded_topic_ids = HashSet::new();
        for topic in &self.topics {
            topic.validate()?;
            if !topic_ids.insert(topic.id.as_str())
                || !folded_topic_ids.insert(topic.id.to_lowercase())
            {
                return Err(DomainError::invalid(
                    "topics",
                    "topic ids must be unique without case collisions",
                ));
            }
        }

        let mut source_ids = HashSet::new();
        for source in &self.sources {
            source.validate()?;
            if source.id == SOFTWARE_MODEL_SOURCE_ID {
                validate_software_model_source(source)?;
            }
            if source.id == BUSINESS_KNOWLEDGE_SOURCE_ID {
                validate_business_knowledge_source(source)?;
            }
            if !topic_ids.contains(source.topic.as_str()) {
                return Err(DomainError::invalid(
                    "sources",
                    format!("source '{}' references unknown topic", source.id),
                ));
            }
            if !source_ids.insert(source.id.as_str()) {
                return Err(DomainError::invalid("sources", "source ids must be unique"));
            }
        }

        let mut route_topics = HashSet::new();
        let mut routed_sources = HashSet::new();
        for route in &self.routes {
            route.validate()?;
            let mut route_sources = HashSet::new();
            if !route_topics.insert(route.topic.as_str()) {
                return Err(DomainError::invalid(
                    "routes",
                    "route topics must be unique",
                ));
            }
            if !topic_ids.contains(route.topic.as_str()) {
                return Err(DomainError::invalid(
                    "routes",
                    format!("route '{}' references unknown topic", route.topic),
                ));
            }
            for source_id in &route.source_order {
                if !route_sources.insert(source_id.as_str()) {
                    return Err(DomainError::invalid(
                        "routes",
                        format!("route '{}' repeats source '{}'", route.topic, source_id),
                    ));
                }
                let Some(source) = self.sources.iter().find(|source| source.id == *source_id)
                else {
                    return Err(DomainError::invalid(
                        "routes",
                        format!(
                            "route '{}' references unknown source '{}'",
                            route.topic, source_id
                        ),
                    ));
                };
                if source.topic != route.topic {
                    return Err(DomainError::invalid(
                        "routes",
                        format!(
                            "route '{}' references source '{}' from topic '{}'",
                            route.topic, source_id, source.topic
                        ),
                    ));
                }
                if !routed_sources.insert(source_id.as_str()) {
                    return Err(DomainError::invalid(
                        "routes",
                        format!("source '{}' appears in more than one route", source_id),
                    ));
                }
            }
        }
        for source in &self.sources {
            if !routed_sources.contains(source.id.as_str()) {
                return Err(DomainError::invalid(
                    "routes",
                    format!("source '{}' is not routed", source.id),
                ));
            }
        }

        Ok(())
    }

    fn validate_history(&self, omitted_through: u64) -> Result<(), DomainError> {
        if self.history.is_empty() {
            return Err(DomainError::invalid("history", "must not be empty"));
        }
        for (index, entry) in self.history.iter().enumerate() {
            entry.validate()?;
            let expected_version = u64::try_from(index)
                .ok()
                .and_then(|value| value.checked_add(omitted_through))
                .and_then(|value| value.checked_add(1))
                .ok_or_else(|| DomainError::invalid("history", "too many entries"))?;
            if entry.version != expected_version {
                return Err(DomainError::invalid(
                    "history",
                    "history versions must start at 1 and be contiguous",
                ));
            }
        }
        let latest_version = self
            .history
            .last()
            .map(|entry| entry.version)
            .expect("history is checked as non-empty");
        if latest_version != self.map_version {
            return Err(DomainError::invalid(
                "history",
                format!(
                    "latest history version {latest_version} must match map_version {}",
                    self.map_version
                ),
            ));
        }
        Ok(())
    }

    /// Adds a source to the map and creates a simple route for its topic when missing.
    pub fn add_source(&mut self, source: KnowledgeMapSource) -> Result<(), DomainError> {
        self.validate()?;
        self.add_source_state(source)?;
        self.validate()
    }

    pub(crate) fn add_source_snapshot(
        &mut self,
        source: KnowledgeMapSource,
        omitted_through: u64,
    ) -> Result<(), DomainError> {
        self.validate_snapshot(omitted_through)?;
        self.add_source_state(source)?;
        self.validate_snapshot(omitted_through)
    }

    fn add_source_state(&mut self, source: KnowledgeMapSource) -> Result<(), DomainError> {
        source.validate()?;
        if self.sources.iter().any(|entry| entry.id == source.id) {
            return Err(DomainError::invalid("id", "source already exists"));
        }
        if !self.topics.iter().any(|topic| topic.id == source.topic) {
            self.topics.push(KnowledgeMapTopic::new(
                source.topic.clone(),
                source.topic.clone(),
                "Added by CLI source registration.".to_owned(),
            )?);
        }
        let source_id = source.id.clone();
        let topic_id = source.topic.clone();
        self.sources.push(source);
        self.ensure_route_contains(&topic_id, &source_id)?;
        self.sort_entries();
        Ok(())
    }

    /// Applies supported source field updates without changing its identity.
    pub fn update_source(&mut self, change: KnowledgeMapChange) -> Result<(), DomainError> {
        self.validate()?;
        self.update_source_state(change)?;
        self.validate()
    }

    pub(crate) fn update_source_snapshot(
        &mut self,
        change: KnowledgeMapChange,
        omitted_through: u64,
    ) -> Result<bool, DomainError> {
        self.validate_snapshot(omitted_through)?;
        let changed = self.update_source_state(change)?;
        self.validate_snapshot(omitted_through)?;
        Ok(changed)
    }

    fn update_source_state(&mut self, change: KnowledgeMapChange) -> Result<bool, DomainError> {
        let Some(source) = self.sources.iter_mut().find(|entry| entry.id == change.id) else {
            return Err(DomainError::invalid("id", "source does not exist"));
        };
        let previous = source.clone();
        if let Some(topic) = change.topic {
            source.topic = required_text("topic", topic)?;
        }
        if let Some(kind) = change.kind {
            source.kind = kind;
        }
        if let Some(uri) = change.uri {
            source.uri = required_text("uri", uri)?;
        }
        if let Some(scope) = change.source_scope {
            SourceScope::parse(scope.as_str())?;
            source.source_scope = Some(scope);
        }
        if let Some(description) = change.description {
            source.description = Some(required_text("description", description)?);
        }
        if *source == previous {
            return Ok(false);
        }
        source.version = source.version.saturating_add(1);

        if !self.topics.iter().any(|topic| topic.id == source.topic) {
            self.topics.push(KnowledgeMapTopic::new(
                source.topic.clone(),
                source.topic.clone(),
                "Added by CLI source update.".to_owned(),
            )?);
        }
        let topic_id = source.topic.clone();
        let source_id = source.id.clone();
        if previous.topic != topic_id {
            self.prune_source_from_other_routes(&source_id, &topic_id);
        }
        self.ensure_route_contains(&topic_id, &source_id)?;
        self.sort_entries();
        Ok(true)
    }

    /// Removes a source and prunes routes that referenced it.
    pub fn remove_source(&mut self, id: &str) -> Result<(), DomainError> {
        self.validate()?;
        self.remove_source_state(id)?;
        self.validate()
    }

    pub(crate) fn remove_source_snapshot(
        &mut self,
        id: &str,
        omitted_through: u64,
    ) -> Result<(), DomainError> {
        self.validate_snapshot(omitted_through)?;
        self.remove_source_state(id)?;
        self.validate_snapshot(omitted_through)
    }

    fn remove_source_state(&mut self, id: &str) -> Result<(), DomainError> {
        let before = self.sources.len();
        self.sources.retain(|source| source.id != id);
        if self.sources.len() == before {
            return Err(DomainError::invalid("id", "source does not exist"));
        }
        for route in &mut self.routes {
            route.source_order.retain(|source_id| source_id != id);
        }
        self.sort_entries();
        Ok(())
    }

    /// Advances the map version and records the mutation in history.
    pub fn record_change(&mut self, action: &str, summary: String, updated_at: String) {
        self.map_version = self.map_version.saturating_add(1);
        self.updated_at = updated_at;
        self.history.push(KnowledgeMapHistoryEntry {
            version: self.map_version,
            action: action.to_owned(),
            actor: "cli".to_owned(),
            summary,
        });
    }

    fn ensure_route_contains(&mut self, topic: &str, source_id: &str) -> Result<bool, DomainError> {
        if let Some(route) = self.routes.iter_mut().find(|route| route.topic == topic) {
            if !route.source_order.iter().any(|id| id == source_id) {
                route.source_order.push(source_id.to_owned());
                return Ok(true);
            }
            return Ok(false);
        }
        self.routes.push(KnowledgeMapRoute {
            topic: topic.to_owned(),
            source_order: vec![source_id.to_owned()],
            fallback: Some("bounded-search".to_owned()),
        });
        Ok(true)
    }

    fn prune_source_from_other_routes(&mut self, source_id: &str, current_topic: &str) {
        for route in &mut self.routes {
            if route.topic != current_topic {
                route.source_order.retain(|id| id != source_id);
            }
        }
    }

    fn sort_entries(&mut self) {
        self.topics.sort_by(|left, right| left.id.cmp(&right.id));
        self.sources.sort_by(|left, right| left.id.cmp(&right.id));
        self.routes
            .sort_by(|left, right| left.topic.cmp(&right.topic));
    }
}

fn validate_software_model_source(source: &KnowledgeMapSource) -> Result<(), DomainError> {
    let compatible = source.topic == SOFTWARE_MODEL_TOPIC_ID
        && source.kind == KnowledgeMapSourceKind::Repo
        && source.uri == SOFTWARE_MODEL_SOURCE_URI
        && source.source_scope.as_deref() == Some(SOFTWARE_MODEL_SOURCE_SCOPE);
    if compatible {
        return Ok(());
    }
    Err(DomainError::invalid(
        "sources",
        format!(
            "reserved source '{SOFTWARE_MODEL_SOURCE_ID}' must use topic '{SOFTWARE_MODEL_TOPIC_ID}', kind 'repo', uri '{SOFTWARE_MODEL_SOURCE_URI}', and scope '{SOFTWARE_MODEL_SOURCE_SCOPE}'"
        ),
    ))
}

fn validate_business_knowledge_source(source: &KnowledgeMapSource) -> Result<(), DomainError> {
    let compatible = source.topic == BUSINESS_KNOWLEDGE_TOPIC_ID
        && source.kind == KnowledgeMapSourceKind::File
        && source.uri.starts_with("knowledge/")
        && source
            .uri
            .rsplit_once('/')
            .is_some_and(|(_, name)| name == BUSINESS_GLOSSARY_FILE_NAME)
        && !source
            .uri
            .contains(['\\', ':', '?', '#', '%', '*', '[', ']'])
        && !source.uri.chars().any(char::is_control)
        && source.uri.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && !part.ends_with('.')
                && part.trim() == part
        })
        && source.source_scope.as_deref() == Some(BUSINESS_KNOWLEDGE_SOURCE_SCOPE);
    if compatible {
        return Ok(());
    }
    Err(DomainError::invalid(
        "sources",
        format!(
            "reserved source '{BUSINESS_KNOWLEDGE_SOURCE_ID}' must use topic '{BUSINESS_KNOWLEDGE_TOPIC_ID}', kind 'file', uri '{BUSINESS_GLOSSARY_RELATIVE_PATH}', and scope '{BUSINESS_KNOWLEDGE_SOURCE_SCOPE}'"
        ),
    ))
}

fn validate_reserved_route(
    routes: &[KnowledgeMapRoute],
    topic: &str,
    source_id: &str,
) -> Result<(), DomainError> {
    let route = routes
        .iter()
        .find(|route| route.topic == topic)
        .ok_or_else(|| {
            DomainError::invalid(
                "routes",
                format!("required reserved route '{topic}' is missing"),
            )
        })?;
    if route.source_order.iter().any(|id| id == source_id) {
        return Ok(());
    }
    Err(DomainError::invalid(
        "routes",
        format!("reserved route '{topic}' must include source '{source_id}'"),
    ))
}

/// Human-readable topic bucket used by agents for routing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeMapTopic {
    pub id: String,
    pub title: String,
    pub description: String,
}

impl KnowledgeMapTopic {
    pub fn new(id: String, title: String, description: String) -> Result<Self, DomainError> {
        let topic = Self {
            id: required_text("topic", id)?,
            title: required_text("title", title)?,
            description: required_text("description", description)?,
        };
        topic.validate()?;
        Ok(topic)
    }

    fn validate(&self) -> Result<(), DomainError> {
        required_text("topic", self.id.as_str())?;
        required_text("title", self.title.as_str())?;
        required_text("description", self.description.as_str())?;
        Ok(())
    }
}

/// Addressable knowledge source that remains authoritative outside the map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeMapSource {
    pub id: String,
    pub topic: String,
    pub kind: KnowledgeMapSourceKind,
    pub uri: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_scope: Option<String>,
    pub read_policy: String,
    pub write_policy: String,
    pub status: String,
    pub version: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl KnowledgeMapSource {
    pub fn new(
        id: String,
        topic: String,
        kind: KnowledgeMapSourceKind,
        uri: String,
        source_scope: Option<String>,
        description: Option<String>,
    ) -> Result<Self, DomainError> {
        if let Some(scope) = source_scope.as_deref() {
            SourceScope::parse(scope)?;
        }
        let source = Self {
            id: required_text("id", id)?,
            topic: required_text("topic", topic)?,
            kind,
            uri: required_text("uri", uri)?,
            source_scope,
            read_policy: "direct".to_owned(),
            write_policy: "manual-review".to_owned(),
            status: "active".to_owned(),
            version: 1,
            description,
        };
        source.validate()?;
        Ok(source)
    }

    fn validate(&self) -> Result<(), DomainError> {
        required_text("id", self.id.as_str())?;
        required_text("topic", self.topic.as_str())?;
        required_text("uri", self.uri.as_str())?;
        required_text("read_policy", self.read_policy.as_str())?;
        required_text("write_policy", self.write_policy.as_str())?;
        required_text("status", self.status.as_str())?;
        if self.version == 0 {
            return Err(DomainError::invalid("version", "must be greater than zero"));
        }
        if let Some(scope) = self.source_scope.as_deref() {
            SourceScope::parse(scope)?;
        }
        Ok(())
    }
}

/// Supported source category labels in the YAML contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KnowledgeMapSourceKind {
    Repo,
    File,
    Doc,
    Config,
    Db,
    Ci,
    Runtime,
    Wiki,
    Monitoring,
}

/// Ordered source route for a topic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeMapRoute {
    pub topic: String,
    #[serde(default)]
    pub source_order: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
}

impl KnowledgeMapRoute {
    fn validate(&self) -> Result<(), DomainError> {
        required_text("topic", self.topic.as_str())?;
        for source_id in &self.source_order {
            required_text("source_order", source_id.as_str())?;
        }
        Ok(())
    }
}

/// Version history entry written after CLI mutations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeMapHistoryEntry {
    pub version: u64,
    pub action: String,
    pub actor: String,
    pub summary: String,
}

impl KnowledgeMapHistoryEntry {
    pub(crate) fn validate(&self) -> Result<(), DomainError> {
        if self.version == 0 {
            return Err(DomainError::invalid(
                "history",
                "version must be greater than zero",
            ));
        }
        required_text("action", self.action.as_str())?;
        required_text("actor", self.actor.as_str())?;
        required_text("summary", self.summary.as_str())?;
        Ok(())
    }
}

/// Optional source changes accepted by the update command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnowledgeMapChange {
    pub id: String,
    pub topic: Option<String>,
    pub kind: Option<KnowledgeMapSourceKind>,
    pub uri: Option<String>,
    pub source_scope: Option<String>,
    pub description: Option<String>,
}

#[cfg(test)]
#[path = "map_tests.rs"]
mod tests;

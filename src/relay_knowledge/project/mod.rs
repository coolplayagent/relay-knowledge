//! Project identity shared by public API responses and adapters.

/// Canonical package and product name used in user-facing output.
pub const PROJECT_NAME: &str = "relay-knowledge";

/// Canonical application directory name used in platform runtime paths.
pub const APP_DIR_NAME: &str = PROJECT_NAME;

/// Default SQLite database filename stored under the resolved data directory.
pub const DATABASE_FILE_NAME: &str = "relay-knowledge.sqlite";

/// Private durable software-feedback directory under the runtime data directory.
pub const FEEDBACK_DIRECTORY_NAME: &str = "feedback";

/// Atomic journal containing feedback evidence, policy, and publication state.
pub const FEEDBACK_JOURNAL_FILE_NAME: &str = "feedback.json";

/// Stable interprocess lock; never removed or replaced while the store is active.
pub const FEEDBACK_LOCK_FILE_NAME: &str = "feedback.lock";

/// Same-directory prepared journal, discarded after interrupted publication.
pub const FEEDBACK_PREPARED_FILE_NAME: &str = "feedback.prepared";

/// Directory under the data directory that stores pluggable storage backends.
pub const STORAGE_BACKENDS_DIR_NAME: &str = "stores";

/// Directory under the storage backends directory that stores repository shards.
pub const REPOSITORY_SHARDS_DIR_NAME: &str = "repositories";

/// SQLite filename used by each partitioned repository shard.
pub const REPOSITORY_SHARD_DATABASE_FILE_NAME: &str = "code.sqlite";

/// Model provider profile configuration filename stored under the config directory.
pub const MODEL_PROFILES_FILE_NAME: &str = "model-profiles.json";

/// Model provider fallback policy filename stored under the config directory.
pub const MODEL_FALLBACK_FILE_NAME: &str = "model-fallback.json";

/// Model catalog cache filename stored under the cache directory.
pub const MODEL_CATALOG_CACHE_FILE_NAME: &str = "model-catalog-cache.json";

/// Repository-relative directory that stores shared agent contracts.
pub const AGENT_CONTRACT_DIR_NAME: &str = "knowledge";

/// Legacy repository contract directory accepted by v3 migration readers.
pub const LEGACY_AGENT_CONTRACT_DIR_NAME: &str = ".knowledge";

/// Repository-relative CodeSpec governance directory.
pub const CODESPEC_DIR_NAME: &str = "codespec";

/// Repository-relative knowledge navigation contract filename.
pub const KNOWLEDGE_MAP_FILE_NAME: &str = "knowledge-map.yaml";

/// Repository-relative knowledge navigation contract path referenced by agents.
pub const KNOWLEDGE_MAP_RELATIVE_PATH: &str = "knowledge/knowledge-map.yaml";

/// Legacy Knowledge Map root used by v1/v2 readers and v3 redirects.
pub const LEGACY_KNOWLEDGE_MAP_RELATIVE_PATH: &str = ".knowledge/knowledge-map.yaml";

/// Retained v1/v2 Knowledge Map root used to preflight and execute v3 rollback.
pub const LEGACY_KNOWLEDGE_MAP_BACKUP_FILE_NAME: &str = "knowledge-map.v2.yaml";

/// Previous legacy Knowledge Map root retained by v1/v2 manifest publication.
pub const LEGACY_KNOWLEDGE_MAP_PREVIOUS_FILE_NAME: &str = "knowledge-map.yaml.previous";

/// Retained visible v3 Knowledge Map root kept after a rollback.
pub const KNOWLEDGE_MAP_V3_RETAINED_FILE_NAME: &str = "knowledge-map.yaml.v3.previous";

/// Retained ordinary publication backup kept outside the visible reader fallback after rollback.
pub const KNOWLEDGE_MAP_V3_RETAINED_BACKUP_FILE_NAME: &str =
    "knowledge-map.yaml.v3.previous.backup";

/// Staged legacy redirect used by the recoverable v3 publication protocol.
pub const LEGACY_KNOWLEDGE_MAP_REDIRECT_PREPARED_FILE_NAME: &str =
    "knowledge-map.yaml.redirect.prepared";

/// Previous legacy root used by the recoverable v3 redirect publication protocol.
pub const LEGACY_KNOWLEDGE_MAP_REDIRECT_PREVIOUS_FILE_NAME: &str =
    "knowledge-map.yaml.redirect.previous";

/// Staged retained root used by the no-follow v3 rollback publication protocol.
pub const LEGACY_KNOWLEDGE_MAP_ROLLBACK_PREPARED_FILE_NAME: &str =
    "knowledge-map.yaml.rollback.prepared";

/// Previous legacy live root used while atomically publishing a v3 rollback.
pub const LEGACY_KNOWLEDGE_MAP_ROLLBACK_PREVIOUS_FILE_NAME: &str =
    "knowledge-map.yaml.rollback.previous";

/// Repository-relative CodeSpec navigation contract filename.
pub const CODESPEC_MAP_FILE_NAME: &str = "codespec-map.yaml";

/// Repository-relative CodeSpec navigation contract path.
pub const CODESPEC_MAP_RELATIVE_PATH: &str = "codespec/codespec-map.yaml";

/// Repository-relative authored business glossary filename.
pub const BUSINESS_GLOSSARY_FILE_NAME: &str = crate::domain::BUSINESS_GLOSSARY_FILE_NAME;

/// Repository-relative authored business glossary path.
pub const BUSINESS_GLOSSARY_RELATIVE_PATH: &str = crate::domain::BUSINESS_GLOSSARY_RELATIVE_PATH;

/// Legacy authored glossary path accepted during v3 migration.
pub const LEGACY_BUSINESS_GLOSSARY_RELATIVE_PATH: &str =
    crate::domain::LEGACY_BUSINESS_GLOSSARY_RELATIVE_PATH;

/// Repository-local directory containing content-addressed Knowledge Map topic shards.
pub const KNOWLEDGE_MAP_TOPICS_DIR_NAME: &str = "topics";

/// Repository-relative prefix containing content-addressed Knowledge Map topic shards.
pub const KNOWLEDGE_MAP_TOPICS_RELATIVE_PREFIX: &str = "knowledge/topics/";

/// Legacy repository-local directory recognized only for bounded migration cleanup.
pub const KNOWLEDGE_MAP_HISTORY_DIR_NAME: &str = "history";

/// Version-check cache filename stored under the cache directory.
pub const VERSION_CHECK_CACHE_FILE_NAME: &str = "version-check-cache.json";

/// Default GitHub repository queried for release metadata.
pub const GITHUB_REPOSITORY_FULL_NAME: &str = "coolplayagent/relay-knowledge";

/// Windows service definition filename for installed background operation.
pub const WINDOWS_SERVICE_DEFINITION_FILE_NAME: &str = "relay-knowledge-service.xml";

/// macOS launchd service definition filename for installed background operation.
pub const MACOS_SERVICE_DEFINITION_FILE_NAME: &str = "com.coolplayagent.relay-knowledge.plist";

/// Linux systemd service definition filename for installed background operation.
pub const LINUX_SERVICE_DEFINITION_FILE_NAME: &str = "relay-knowledge.service";

/// Lifecycle checkpoint filename stored beside generated service definitions.
pub const SERVICE_LIFECYCLE_CHECKPOINT_FILE_NAME: &str = "relay-knowledge-service-lifecycle.json";

/// Resident MCP adapter identity reported in unified API metadata.
pub const MCP_ADAPTER_NAME: &str = "relay-knowledge-mcp";

/// Local ACP adapter identity reported in unified API metadata.
pub const ACP_LOCAL_ADAPTER_NAME: &str = "relay-knowledge-acp-local";

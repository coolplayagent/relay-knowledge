use serde::{Deserialize, Serialize};

use super::super::{DomainError, FreshnessPolicy, error::required_text};
use super::CodeRepositorySelector;
use super::validation::{check_qualifier_budget, normalize_filter_list};

#[derive(Debug, Clone, PartialEq, Eq)]
struct FieldQualifiers {
    search_text: String,
    kind_filters: Vec<String>,
    language_filters: Vec<String>,
    path_substrings: Vec<String>,
    name_substrings: Vec<String>,
}

fn parse_field_qualifiers(query: &str) -> Result<FieldQualifiers, DomainError> {
    let mut plain_terms = Vec::new();
    let mut qualifiers = FieldQualifiers {
        search_text: String::new(),
        kind_filters: Vec::new(),
        language_filters: Vec::new(),
        path_substrings: Vec::new(),
        name_substrings: Vec::new(),
    };

    for token in query.split_whitespace() {
        if !push_field_qualifier(token, &mut qualifiers)? {
            plain_terms.push(token);
        }
    }

    qualifiers.search_text = plain_terms.join(" ");
    if qualifiers.search_text.is_empty() && !query.trim().is_empty() {
        qualifiers.search_text = query.trim().to_owned();
    }

    Ok(qualifiers)
}

fn push_field_qualifier(
    token: &str,
    qualifiers: &mut FieldQualifiers,
) -> Result<bool, DomainError> {
    let Some((prefix, value)) = token.split_once(':') else {
        return Ok(false);
    };
    if value.is_empty() || value.starts_with(':') {
        return Ok(false);
    }
    let (field, values, lowercase) = match prefix.to_ascii_lowercase().as_str() {
        "kind" => ("query_kind_filters", &mut qualifiers.kind_filters, true),
        "lang" | "language" => ("language_filter", &mut qualifiers.language_filters, true),
        "path" => (
            "query_path_substrings",
            &mut qualifiers.path_substrings,
            false,
        ),
        "name" => (
            "query_name_substrings",
            &mut qualifiers.name_substrings,
            false,
        ),
        _ => return Ok(false),
    };
    for value in value.split(',').filter(|value| !value.is_empty()) {
        let value = if lowercase {
            value.to_ascii_lowercase()
        } else {
            value.to_owned()
        };
        if !values.contains(&value) {
            values.push(value);
            check_qualifier_budget(field, values)?;
        }
    }
    Ok(true)
}

/// Retrieval query kind for code graph and lexical search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodeQueryKind {
    Hybrid,
    Symbol,
    Definition,
    References,
    Callers,
    Callees,
    Imports,
    Sbom,
    Impact,
}

/// Code repository retrieval request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeRetrievalRequest {
    pub query: String,
    pub repository: CodeRepositorySelector,
    pub code_query_kind: CodeQueryKind,
    pub limit: usize,
    pub freshness_policy: FreshnessPolicy,
    #[serde(default)]
    pub exclude_generated: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub query_kind_filters: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(deserialize_with = "crate::domain::deserialize_code_language_filters")]
    pub query_language_filters: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub query_path_substrings: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub query_name_substrings: Vec<String>,
}

impl CodeRetrievalRequest {
    /// An explicit Rust scope and a two-part type name request an inherent
    /// method or enum variant. Module paths and `Self` need different lexical evidence.
    pub(crate) fn rust_type_member(&self) -> Option<(&str, &str)> {
        if !matches!(
            self.code_query_kind,
            CodeQueryKind::Definition | CodeQueryKind::Symbol
        ) || (self.query_language_filters != ["rust"]
            && self.repository.language_filters != ["rust"])
        {
            return None;
        }
        let (owner, member) = self.query.split_once("::")?;
        (owner != "Self"
            && owner.starts_with(|c: char| c.is_ascii_uppercase())
            && crate::domain::code_call_targets::simple_identifier(owner)
            && crate::domain::code_call_targets::simple_identifier(member))
        .then_some((owner, member))
    }

    /// Recheck a deserialized request. A typed client may have already
    /// extracted the filters and sent only the search terms in `query`.
    pub(crate) fn revalidate(self) -> Result<Self, DomainError> {
        let selector = self.repository;
        let mut validated = Self::new(
            self.query,
            CodeRepositorySelector::new(
                selector.repository,
                selector.ref_selector,
                selector.path_filters,
                selector.language_filters,
            )?,
            self.code_query_kind,
            self.limit,
            self.freshness_policy,
        )?;
        validated.exclude_generated = self.exclude_generated;
        for (field, mut supplied, parsed, lowercase) in [
            (
                "query_kind_filters",
                self.query_kind_filters,
                &mut validated.query_kind_filters,
                true,
            ),
            (
                "language_filter",
                self.query_language_filters,
                &mut validated.query_language_filters,
                true,
            ),
            (
                "query_path_substrings",
                self.query_path_substrings,
                &mut validated.query_path_substrings,
                false,
            ),
            (
                "query_name_substrings",
                self.query_name_substrings,
                &mut validated.query_name_substrings,
                false,
            ),
        ] {
            if supplied.is_empty() {
                continue;
            }
            check_qualifier_budget(field, &supplied)?;
            if lowercase {
                for value in &mut supplied {
                    value.make_ascii_lowercase();
                }
            }
            let supplied = normalize_filter_list(field, supplied)?;
            // Combining different lists with OR could widen the search.
            // Keep the inline order when both sets have the same values.
            if parsed.is_empty() {
                *parsed = supplied;
            } else if parsed.len() != supplied.len()
                || !parsed.iter().all(|value| supplied.contains(value))
            {
                return Err(DomainError::invalid(
                    field,
                    "conflicts with inline query filters",
                ));
            }
        }
        Ok(validated)
    }

    /// Validates query text and result limits before storage is consulted.
    pub fn new(
        query: impl Into<String>,
        repository: CodeRepositorySelector,
        code_query_kind: CodeQueryKind,
        limit: usize,
        freshness_policy: FreshnessPolicy,
    ) -> Result<Self, DomainError> {
        let limit = match limit {
            1..=50 => limit,
            0 => return Err(DomainError::invalid("limit", "must be greater than zero")),
            _ => return Err(DomainError::invalid("limit", "must be 50 or less")),
        };

        let qualifiers = parse_field_qualifiers(&required_text("query", query)?)?;

        Ok(Self {
            query: qualifiers.search_text,
            repository,
            code_query_kind,
            limit,
            freshness_policy,
            exclude_generated: false,
            query_kind_filters: qualifiers.kind_filters,
            query_language_filters: crate::domain::normalize_code_filter_list(
                "language_filter",
                qualifiers.language_filters,
            )?,
            query_path_substrings: qualifiers.path_substrings,
            query_name_substrings: qualifiers.name_substrings,
        })
    }
}

/// Feature-flag graph query over an indexed repository scope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeFeatureFlagRequest {
    #[serde(default)]
    pub filters: super::CodeConfigFilter,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    pub repository: CodeRepositorySelector,
    pub limit: usize,
    pub freshness_policy: FreshnessPolicy,
}

impl CodeFeatureFlagRequest {
    /// Validate configuration filters at the shared domain boundary.
    pub fn with_filters(mut self, filters: super::CodeConfigFilter) -> Result<Self, DomainError> {
        self.filters = filters.validate()?;
        Ok(self)
    }

    /// Validates optional filter text and bounds the number of returned flags.
    pub fn new(
        query: Option<String>,
        repository: CodeRepositorySelector,
        limit: usize,
        freshness_policy: FreshnessPolicy,
    ) -> Result<Self, DomainError> {
        let limit = match limit {
            1..=100 => limit,
            0 => return Err(DomainError::invalid("limit", "must be greater than zero")),
            _ => return Err(DomainError::invalid("limit", "must be 100 or less")),
        };
        let query = query
            .map(|value| required_text("query", value))
            .transpose()?;

        Ok(Self {
            filters: super::CodeConfigFilter::default(),
            query,
            repository,
            limit,
            freshness_policy,
        })
    }
}

/// Code impact analysis request over a Git diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeImpactRequest {
    pub repository: CodeRepositorySelector,
    pub base_ref: String,
    pub head_ref: String,
    pub limit: usize,
}

impl CodeImpactRequest {
    /// Validates diff refs and bounds the impact result count.
    pub fn new(
        repository: CodeRepositorySelector,
        base_ref: impl Into<String>,
        head_ref: impl Into<String>,
        limit: usize,
    ) -> Result<Self, DomainError> {
        let limit = match limit {
            1..=100 => limit,
            0 => return Err(DomainError::invalid("limit", "must be greater than zero")),
            _ => return Err(DomainError::invalid("limit", "must be 100 or less")),
        };

        Ok(Self {
            repository,
            base_ref: required_text("base_ref", base_ref)?,
            head_ref: required_text("head_ref", head_ref)?,
            limit,
        })
    }
}

/// Retrieval layer that contributed to a code hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodeRetrievalLayer {
    Lexical,
    Symbol,
    Definition,
    Reference,
    CallGraph,
    ImportGraph,
    Sbom,
    Impact,
    TextFallback,
}

impl CodeRetrievalLayer {
    /// Stable storage and API representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lexical => "lexical",
            Self::Symbol => "symbol",
            Self::Definition => "definition",
            Self::Reference => "reference",
            Self::CallGraph => "call_graph",
            Self::ImportGraph => "import_graph",
            Self::Sbom => "sbom",
            Self::Impact => "impact",
            Self::TextFallback => "text_fallback",
        }
    }
}

#[cfg(test)]
#[path = "retrieval_request_tests.rs"]
mod tests;

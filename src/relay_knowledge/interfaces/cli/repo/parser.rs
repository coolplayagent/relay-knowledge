use crate::domain::{
    BusinessKnowledgeQueryKind, FrameworkKind, FrameworkNodeKind, FreshnessPolicy,
    SoftwareExportProfile, SoftwareGlobalKind,
};

#[cfg(test)]
use super::query::parse_query_kind;
use super::{
    CliError, RepoCommand, parse_freshness,
    query::{parse_context, parse_query},
    value_after,
};

pub fn parse_repo(tokens: &[String]) -> Result<RepoCommand, CliError> {
    match tokens.first().map(String::as_str) {
        Some("list") if tokens.len() == 1 => Ok(RepoCommand::List),
        Some("list") => Err(CliError::UnexpectedArgument(tokens[1].clone())),
        Some("register") => parse_register(&tokens[1..]),
        Some("remove") => parse_remove(&tokens[1..]),
        Some("index") => parse_index(&tokens[1..]),
        Some("index-worker") => parse_index_worker(&tokens[1..]),
        Some("scope") => parse_scope(&tokens[1..]),
        Some("update") => parse_update(&tokens[1..]),
        Some("query") => parse_query(&tokens[1..]),
        Some("graph") => parse_graph(&tokens[1..]),
        Some("context") => parse_context(&tokens[1..]),
        Some("feature-flags") => parse_feature_flags(&tokens[1..]),
        Some("framework") => parse_framework_graph(&tokens[1..]),
        Some("impact") => parse_impact(&tokens[1..]),
        Some("status") => parse_status(&tokens[1..]),
        Some("diagnostics") => super::diagnostics::parse(&tokens[1..]),
        Some("report") => parse_report(&tokens[1..]),
        Some("software") => parse_software(&tokens[1..]),
        Some("business") => parse_business(&tokens[1..]),
        Some("view") => super::view::parse_view(&tokens[1..]).map(RepoCommand::View),
        Some(other) => Err(CliError::UnexpectedArgument(other.to_owned())),
        None => Err(CliError::UnexpectedArgument("repo".to_owned())),
    }
}

fn parse_graph(tokens: &[String]) -> Result<RepoCommand, CliError> {
    let alias = positional_alias(tokens)?;
    let mut focus_path = None;
    let mut depth = 1_u8;
    let mut ref_selector = "HEAD".to_owned();
    let mut path_filters = Vec::new();
    let mut node_limit = crate::domain::REPOSITORY_GRAPH_DEFAULT_NODE_LIMIT;
    let mut edge_limit = crate::domain::REPOSITORY_GRAPH_DEFAULT_EDGE_LIMIT;
    let mut index = 1;
    while index < tokens.len() {
        match tokens[index].as_str() {
            "--focus" => {
                focus_path = Some(value_after(tokens, index, "--focus")?);
                index += 2;
            }
            "--depth" => {
                let value = value_after(tokens, index, "--depth")?;
                depth = value
                    .parse::<u8>()
                    .map_err(|_| CliError::UnexpectedArgument(value.clone()))?;
                index += 2;
            }
            "--ref" => {
                ref_selector = value_after(tokens, index, "--ref")?;
                index += 2;
            }
            "--path" => {
                path_filters.push(value_after(tokens, index, "--path")?);
                index += 2;
            }
            "--node-limit" => {
                let value = value_after(tokens, index, "--node-limit")?;
                node_limit = value
                    .parse::<usize>()
                    .map_err(|_| CliError::InvalidLimit(value.clone()))?;
                index += 2;
            }
            "--edge-limit" => {
                let value = value_after(tokens, index, "--edge-limit")?;
                edge_limit = value
                    .parse::<usize>()
                    .map_err(|_| CliError::InvalidLimit(value.clone()))?;
                index += 2;
            }
            other => return Err(CliError::UnexpectedArgument(other.to_owned())),
        }
    }

    Ok(RepoCommand::Graph {
        alias,
        focus_path: focus_path.ok_or(CliError::MissingValue("--focus"))?,
        depth,
        ref_selector,
        path_filters,
        node_limit,
        edge_limit,
    })
}

fn parse_register(tokens: &[String]) -> Result<RepoCommand, CliError> {
    let root_path = tokens
        .first()
        .filter(|value| !value.starts_with('-'))
        .cloned()
        .ok_or(CliError::MissingValue("<path>"))?;
    let mut alias = None;
    let mut path_filters = Vec::new();
    let mut language_filters = Vec::new();
    let mut index = 1;
    while index < tokens.len() {
        match tokens[index].as_str() {
            "--alias" => {
                alias = Some(value_after(tokens, index, "--alias")?);
                index += 2;
            }
            "--path" => {
                path_filters.push(value_after(tokens, index, "--path")?);
                index += 2;
            }
            "--language" => {
                language_filters.push(value_after(tokens, index, "--language")?);
                index += 2;
            }
            other => return Err(CliError::UnexpectedArgument(other.to_owned())),
        }
    }

    Ok(RepoCommand::Register {
        root_path,
        alias: alias.unwrap_or_default(),
        path_filters,
        language_filters,
    })
}

fn parse_remove(tokens: &[String]) -> Result<RepoCommand, CliError> {
    let alias = positional_alias(tokens)?;
    if let Some(extra) = tokens.get(1) {
        return Err(CliError::UnexpectedArgument(extra.clone()));
    }

    Ok(RepoCommand::Remove { alias })
}

fn parse_index(tokens: &[String]) -> Result<RepoCommand, CliError> {
    if tokens.first().map(String::as_str) == Some("--reset") {
        let alias = tokens
            .get(1)
            .filter(|value| !value.starts_with('-'))
            .cloned()
            .ok_or(CliError::MissingValue("<alias>"))?;
        if let Some(extra) = tokens.get(2) {
            return Err(CliError::UnexpectedArgument(extra.clone()));
        }

        return Ok(RepoCommand::IndexReset { alias });
    }

    let alias = positional_alias(tokens)?;
    let mut ref_selector = "HEAD".to_owned();
    let mut ref_was_set = false;
    let mut dry_run = false;
    let mut reset = false;
    let mut reuse_historical = false;
    let mut index = 1;
    while index < tokens.len() {
        match tokens[index].as_str() {
            "--ref" => {
                ref_selector = value_after(tokens, index, "--ref")?;
                ref_was_set = true;
                index += 2;
            }
            "--dry-run" => {
                dry_run = true;
                index += 1;
            }
            "--reset" => {
                reset = true;
                index += 1;
            }
            "--reuse-historical" => {
                reuse_historical = true;
                index += 1;
            }
            other => return Err(CliError::UnexpectedArgument(other.to_owned())),
        }
    }
    if reset {
        if dry_run {
            return Err(CliError::UnexpectedArgument("--dry-run".to_owned()));
        }
        if ref_was_set {
            return Err(CliError::UnexpectedArgument("--ref".to_owned()));
        }
        if reuse_historical {
            return Err(CliError::UnexpectedArgument(
                "--reuse-historical".to_owned(),
            ));
        }

        return Ok(RepoCommand::IndexReset { alias });
    }

    Ok(RepoCommand::Index {
        alias,
        ref_selector,
        dry_run,
        reuse_historical,
    })
}

fn parse_index_worker(tokens: &[String]) -> Result<RepoCommand, CliError> {
    let mut task_id = None;
    let mut index = 0;
    while index < tokens.len() {
        match tokens[index].as_str() {
            "--task-id" => {
                task_id = Some(value_after(tokens, index, "--task-id")?);
                index += 2;
            }
            other => return Err(CliError::UnexpectedArgument(other.to_owned())),
        }
    }

    Ok(RepoCommand::IndexWorker { task_id })
}

fn parse_scope(tokens: &[String]) -> Result<RepoCommand, CliError> {
    if tokens.first().map(String::as_str) != Some("preview") {
        return Err(CliError::UnexpectedArgument(
            tokens
                .first()
                .cloned()
                .unwrap_or_else(|| "scope".to_owned()),
        ));
    }
    let alias = tokens
        .get(1)
        .filter(|value| !value.starts_with('-'))
        .cloned()
        .ok_or(CliError::MissingValue("<alias>"))?;
    let mut ref_selector = "HEAD".to_owned();
    let mut index = 2;
    while index < tokens.len() {
        match tokens[index].as_str() {
            "--ref" => {
                ref_selector = value_after(tokens, index, "--ref")?;
                index += 2;
            }
            other => return Err(CliError::UnexpectedArgument(other.to_owned())),
        }
    }

    Ok(RepoCommand::ScopePreview {
        alias,
        ref_selector,
    })
}

fn parse_update(tokens: &[String]) -> Result<RepoCommand, CliError> {
    let alias = positional_alias(tokens)?;
    let mut base_ref = None;
    let mut head_ref = None;
    let mut index = 1;
    while index < tokens.len() {
        match tokens[index].as_str() {
            "--base" if base_ref.is_none() => {
                base_ref = Some(value_after(tokens, index, "--base")?);
                index += 2;
            }
            "--head" if head_ref.is_none() => {
                head_ref = Some(value_after(tokens, index, "--head")?);
                index += 2;
            }
            other => return Err(CliError::UnexpectedArgument(other.to_owned())),
        }
    }

    Ok(RepoCommand::Update {
        alias,
        base_ref,
        head_ref,
    })
}

fn parse_feature_flags(tokens: &[String]) -> Result<RepoCommand, CliError> {
    let alias = positional_alias(tokens)?;
    let mut filters = crate::domain::CodeConfigFilter::default();
    let mut query = None;
    let mut limit = 50;
    let mut ref_selector = "HEAD".to_owned();
    let mut path_filters = Vec::new();
    let mut language_filters = Vec::new();
    let mut freshness = FreshnessPolicy::AllowStale;
    let mut index = 1;
    while index < tokens.len() {
        match tokens[index].as_str() {
            "--domain" | "--source" => {
                let option = if tokens[index] == "--domain" {
                    "--domain"
                } else {
                    "--source"
                };
                let value = value_after(tokens, index, option)?;
                if value.starts_with('-') {
                    return Err(CliError::MissingValue(option));
                }
                if option == "--domain" {
                    filters.domain = Some(value);
                } else {
                    filters.source = Some(value);
                }
                index += 2;
            }
            "--hot-reload" => {
                let value = value_after(tokens, index, "--hot-reload")?;
                filters.hot_reload = Some(value.parse::<bool>().map_err(|_| {
                    CliError::UnexpectedArgument("--hot-reload requires true or false".into())
                })?);
                index += 2;
            }
            "--consistency" => {
                filters.consistency = true;
                index += 1;
            }

            "--query" => {
                let (value, next_index) = collect_query_value(tokens, index, "--query")?;
                query = Some(value);
                index = next_index;
            }
            "--limit" => {
                let value = value_after(tokens, index, "--limit")?;
                limit = value
                    .parse::<usize>()
                    .map_err(|_| CliError::InvalidLimit(value.clone()))?;
                index += 2;
            }
            "--ref" => {
                ref_selector = value_after(tokens, index, "--ref")?;
                index += 2;
            }
            "--path" => {
                path_filters.push(value_after(tokens, index, "--path")?);
                index += 2;
            }
            "--language" => {
                language_filters.push(value_after(tokens, index, "--language")?);
                index += 2;
            }
            "--freshness" => {
                freshness = parse_freshness(&value_after(tokens, index, "--freshness")?)?;
                index += 2;
            }
            other if !other.starts_with('-') && query.is_none() => {
                let (value, next_index) = collect_positional_query(tokens, index);
                query = Some(value);
                index = next_index;
            }
            other => return Err(CliError::UnexpectedArgument(other.to_owned())),
        }
    }

    let filters = filters
        .validate()
        .map_err(|e| CliError::UnexpectedArgument(e.to_string()))?;
    Ok(RepoCommand::FeatureFlags {
        filters,
        alias,
        query,
        limit,
        ref_selector,
        path_filters,
        language_filters,
        freshness,
    })
}

fn parse_framework_graph(tokens: &[String]) -> Result<RepoCommand, CliError> {
    let alias = positional_alias(tokens)?;
    let mut query = None;
    let mut frameworks = Vec::new();
    let mut kinds = Vec::new();
    let mut limit = 50;
    let mut ref_selector = "HEAD".to_owned();
    let mut path_filters = Vec::new();
    let mut freshness = FreshnessPolicy::AllowStale;
    let mut index = 1;
    while index < tokens.len() {
        match tokens[index].as_str() {
            "--query" => {
                let (value, next_index) = collect_query_value(tokens, index, "--query")?;
                query = Some(value);
                index = next_index;
            }
            "--framework" => {
                let value = value_after(tokens, index, "--framework")?;
                frameworks.push(parse_framework_kind(&value)?);
                index += 2;
            }
            "--kind" => {
                let value = value_after(tokens, index, "--kind")?;
                kinds.push(parse_framework_node_kind(&value)?);
                index += 2;
            }
            "--limit" => {
                let value = value_after(tokens, index, "--limit")?;
                limit = value
                    .parse::<usize>()
                    .map_err(|_| CliError::InvalidLimit(value.clone()))?;
                index += 2;
            }
            "--ref" => {
                ref_selector = value_after(tokens, index, "--ref")?;
                index += 2;
            }
            "--path" => {
                path_filters.push(value_after(tokens, index, "--path")?);
                index += 2;
            }
            "--freshness" => {
                freshness = parse_freshness(&value_after(tokens, index, "--freshness")?)?;
                index += 2;
            }
            other if !other.starts_with('-') && query.is_none() => {
                let (value, next_index) = collect_positional_query(tokens, index);
                query = Some(value);
                index = next_index;
            }
            other => return Err(CliError::UnexpectedArgument(other.to_owned())),
        }
    }

    Ok(RepoCommand::FrameworkGraph {
        alias,
        query,
        frameworks,
        kinds,
        limit,
        ref_selector,
        path_filters,
        freshness,
    })
}

fn parse_framework_kind(value: &str) -> Result<FrameworkKind, CliError> {
    match value {
        "angular" => Ok(FrameworkKind::Angular),
        "vue" => Ok(FrameworkKind::Vue),
        other => Err(CliError::UnexpectedArgument(other.to_owned())),
    }
}

fn parse_framework_node_kind(value: &str) -> Result<FrameworkNodeKind, CliError> {
    match value {
        "component" => Ok(FrameworkNodeKind::Component),
        "directive" => Ok(FrameworkNodeKind::Directive),
        "pipe" => Ok(FrameworkNodeKind::Pipe),
        "template" => Ok(FrameworkNodeKind::Template),
        "input" => Ok(FrameworkNodeKind::Input),
        "output" => Ok(FrameworkNodeKind::Output),
        "prop" => Ok(FrameworkNodeKind::Prop),
        "emit" => Ok(FrameworkNodeKind::Emit),
        "model" => Ok(FrameworkNodeKind::Model),
        "slot" => Ok(FrameworkNodeKind::Slot),
        "template-variable" => Ok(FrameworkNodeKind::TemplateVariable),
        "control-flow" => Ok(FrameworkNodeKind::ControlFlow),
        other => Err(CliError::UnexpectedArgument(other.to_owned())),
    }
}

fn parse_impact(tokens: &[String]) -> Result<RepoCommand, CliError> {
    let alias = positional_alias(tokens)?;
    let (base_ref, head_ref, limit) = parse_base_head_limit(tokens, 1, 100)?;

    Ok(RepoCommand::Impact {
        alias,
        base_ref: base_ref.ok_or(CliError::MissingValue("--base"))?,
        head_ref: head_ref.ok_or(CliError::MissingValue("--head"))?,
        limit,
    })
}

fn parse_status(tokens: &[String]) -> Result<RepoCommand, CliError> {
    let alias = positional_alias(tokens)?;
    let mut expect_commit = None;
    let mut required_paths = Vec::new();
    let mut index = 1;
    while index < tokens.len() {
        match tokens[index].as_str() {
            "--expect-commit" if expect_commit.is_none() => {
                expect_commit = Some(value_after(tokens, index, "--expect-commit")?);
            }
            "--require-path" => required_paths.push(value_after(tokens, index, "--require-path")?),
            other => return Err(CliError::UnexpectedArgument(other.to_owned())),
        }
        index += 2;
    }
    crate::domain::CodeRepositoryStatusRequest::new(alias, expect_commit, required_paths)
        .map(RepoCommand::Status)
        .map_err(|err| CliError::UnexpectedArgument(err.to_string()))
}

fn parse_report(tokens: &[String]) -> Result<RepoCommand, CliError> {
    Ok(RepoCommand::Report {
        alias: positional_alias(tokens)?,
    })
}

fn parse_software(tokens: &[String]) -> Result<RepoCommand, CliError> {
    if tokens.first().map(String::as_str) == Some("export") {
        return parse_software_export(&tokens[1..]);
    }
    let alias = positional_alias(tokens)?;
    let mut ref_selector = "HEAD".to_owned();
    let mut kind = SoftwareGlobalKind::All;
    let mut freshness = FreshnessPolicy::AllowStale;
    let mut limit = 100;
    let mut path_filters = Vec::new();
    let mut cursor = None;
    let mut index = 1;
    while index < tokens.len() {
        match tokens[index].as_str() {
            "--cursor" => {
                cursor = Some(value_after(tokens, index, "--cursor")?);
                index += 2;
            }
            "--path" => {
                path_filters.push(value_after(tokens, index, "--path")?);
                index += 2;
            }
            "--ref" => {
                ref_selector = value_after(tokens, index, "--ref")?;
                index += 2;
            }
            "--kind" => {
                kind = parse_software_kind(&value_after(tokens, index, "--kind")?)?;
                index += 2;
            }
            "--freshness" => {
                freshness = parse_freshness(&value_after(tokens, index, "--freshness")?)?;
                index += 2;
            }
            "--limit" => {
                let value = value_after(tokens, index, "--limit")?;
                limit = value
                    .parse::<usize>()
                    .map_err(|_| CliError::InvalidLimit(value.clone()))?;
                index += 2;
            }
            other => return Err(CliError::UnexpectedArgument(other.to_owned())),
        }
    }

    Ok(RepoCommand::Software {
        cursor,
        path_filters,
        alias,
        ref_selector,
        kind,
        freshness,
        limit,
    })
}

fn parse_software_export(tokens: &[String]) -> Result<RepoCommand, CliError> {
    let alias = positional_alias(tokens)?;
    let mut ref_selector = "HEAD".to_owned();
    let mut profile = None;
    let mut freshness = FreshnessPolicy::AllowStale;
    let mut limit = 500;
    let mut index = 1;
    while index < tokens.len() {
        match tokens[index].as_str() {
            "--ref" => {
                ref_selector = value_after(tokens, index, "--ref")?;
                index += 2;
            }
            "--profile" => {
                let value = value_after(tokens, index, "--profile")?;
                profile = SoftwareExportProfile::parse(&value);
                if profile.is_none() {
                    return Err(CliError::UnexpectedArgument(value));
                }
                index += 2;
            }
            "--freshness" => {
                freshness = parse_freshness(&value_after(tokens, index, "--freshness")?)?;
                index += 2;
            }
            "--limit" => {
                let value = value_after(tokens, index, "--limit")?;
                limit = value
                    .parse::<usize>()
                    .map_err(|_| CliError::InvalidLimit(value.clone()))?;
                index += 2;
            }
            other => return Err(CliError::UnexpectedArgument(other.to_owned())),
        }
    }

    Ok(RepoCommand::SoftwareExport {
        alias,
        ref_selector,
        profile: profile.ok_or(CliError::MissingValue("--profile"))?,
        freshness,
        limit,
    })
}

fn parse_business(tokens: &[String]) -> Result<RepoCommand, CliError> {
    let alias = positional_alias(tokens)?;
    let mut ref_selector = "HEAD".to_owned();
    let mut domain = None;
    let mut query = None;
    let mut kind = BusinessKnowledgeQueryKind::All;
    let mut freshness = FreshnessPolicy::AllowStale;
    let mut limit = 100;
    let mut index = 1;
    while index < tokens.len() {
        match tokens[index].as_str() {
            "--ref" => {
                ref_selector = value_after(tokens, index, "--ref")?;
                index += 2;
            }
            "--domain" => {
                domain = Some(value_after(tokens, index, "--domain")?);
                index += 2;
            }
            "--query" => {
                let (value, next) = collect_query_value(tokens, index, "--query")?;
                query = Some(value);
                index = next;
            }
            "--kind" => {
                kind = match value_after(tokens, index, "--kind")?.as_str() {
                    "terms" => BusinessKnowledgeQueryKind::Terms,
                    "mappings" => BusinessKnowledgeQueryKind::Mappings,
                    "all" => BusinessKnowledgeQueryKind::All,
                    value => return Err(CliError::UnexpectedArgument(value.to_owned())),
                };
                index += 2;
            }
            "--freshness" => {
                freshness = parse_freshness(&value_after(tokens, index, "--freshness")?)?;
                index += 2;
            }
            "--limit" => {
                let value = value_after(tokens, index, "--limit")?;
                limit = value
                    .parse::<usize>()
                    .map_err(|_| CliError::InvalidLimit(value.clone()))?;
                index += 2;
            }
            other => return Err(CliError::UnexpectedArgument(other.to_owned())),
        }
    }
    Ok(RepoCommand::Business {
        alias,
        ref_selector,
        domain,
        query,
        kind,
        freshness,
        limit,
    })
}

fn collect_query_value(
    tokens: &[String],
    index: usize,
    flag: &'static str,
) -> Result<(String, usize), CliError> {
    let first = value_after(tokens, index, flag)?;
    let mut values = vec![first];
    let mut next = index + 2;
    while next < tokens.len() && !tokens[next].starts_with('-') {
        values.push(tokens[next].clone());
        next += 1;
    }

    Ok((values.join(" "), next))
}

fn collect_positional_query(tokens: &[String], index: usize) -> (String, usize) {
    let mut values = Vec::new();
    let mut next = index;
    while next < tokens.len() && !tokens[next].starts_with('-') {
        values.push(tokens[next].clone());
        next += 1;
    }

    (values.join(" "), next)
}

fn parse_base_head_limit(
    tokens: &[String],
    start_index: usize,
    default_limit: usize,
) -> Result<(Option<String>, Option<String>, usize), CliError> {
    let mut base_ref = None;
    let mut head_ref = None;
    let mut limit = default_limit;
    let mut index = start_index;
    while index < tokens.len() {
        match tokens[index].as_str() {
            "--base" => {
                base_ref = Some(value_after(tokens, index, "--base")?);
                index += 2;
            }
            "--head" => {
                head_ref = Some(value_after(tokens, index, "--head")?);
                index += 2;
            }
            "--limit" => {
                let value = value_after(tokens, index, "--limit")?;
                limit = value
                    .parse::<usize>()
                    .map_err(|_| CliError::InvalidLimit(value.clone()))?;
                index += 2;
            }
            other => return Err(CliError::UnexpectedArgument(other.to_owned())),
        }
    }

    Ok((base_ref, head_ref, limit))
}

fn positional_alias(tokens: &[String]) -> Result<String, CliError> {
    tokens
        .first()
        .filter(|value| !value.starts_with('-'))
        .cloned()
        .ok_or(CliError::MissingValue("<alias>"))
}

fn parse_software_kind(value: &str) -> Result<SoftwareGlobalKind, CliError> {
    match value {
        "dependencies" => Ok(SoftwareGlobalKind::Dependencies),
        "sdks" => Ok(SoftwareGlobalKind::Sdks),
        "files" => Ok(SoftwareGlobalKind::Files),
        "topics" => Ok(SoftwareGlobalKind::Topics),
        "relationships" => Ok(SoftwareGlobalKind::Relationships),
        "build" => Ok(SoftwareGlobalKind::Build),
        "modules" => Ok(SoftwareGlobalKind::Modules),
        "iac" => Ok(SoftwareGlobalKind::Iac),
        "design" => Ok(SoftwareGlobalKind::Design),
        "systems" => Ok(SoftwareGlobalKind::Systems),
        "apis" => Ok(SoftwareGlobalKind::Apis),
        "resources" => Ok(SoftwareGlobalKind::Resources),
        "tests" => Ok(SoftwareGlobalKind::Tests),
        "deployments" => Ok(SoftwareGlobalKind::Deployments),
        "releases" => Ok(SoftwareGlobalKind::Releases),
        "statements" => Ok(SoftwareGlobalKind::Statements),
        "conflicts" => Ok(SoftwareGlobalKind::Conflicts),
        "all" => Ok(SoftwareGlobalKind::All),
        other => Err(CliError::InvalidSoftwareKind(other.to_owned())),
    }
}

#[cfg(test)]
#[path = "parser_tests.rs"]
mod parser_tests;

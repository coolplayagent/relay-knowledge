//! Candidate evidence for an unresolved Java invocation on a local factory
//! result. These checks never bind a call or infer static dispatch.

use super::{AmbiguousCalleeContext, CallRow, CalleeImplementationCandidate, same_parent_path};

// Fetch the lexical owner's header only for candidate methods, with an
// indexed lookup on (scope, name, path). A nested owner cannot match by leaf.
pub(super) const OWNER_HEADER: &str = "
    CASE WHEN s.language_id = 'java' AND s.kind = 'method'
        AND s.type_owner_identity IS NOT NULL
        AND json_extract(s.type_owner_json, '$.relation') = 'direct_member'
        AND json_extract(s.type_owner_json, '$.resolution_state') = 'resolved'
    THEN (
        SELECT owner.signature FROM code_repository_symbols owner
        WHERE owner.source_scope = s.source_scope
          AND owner.name = json_extract(s.type_owner_json, '$.target_hint')
          AND owner.path = s.path AND owner.file_id = s.file_id
          AND owner.type_owner_identity = s.type_owner_identity
          AND owner.language_id = 'java' AND owner.kind IN ('class', 'interface')
          AND json_extract(owner.type_owner_json, '$.relation') = 'declaration'
          AND json_extract(owner.type_owner_json, '$.resolution_state') = 'resolved'
          AND length(CAST(owner.signature AS BLOB)) <= 1024
        LIMIT 1
    ) END, CASE WHEN s.language_id = 'java' THEN s.type_owner_identity END";

#[derive(PartialEq)]
pub(super) struct FactoryReturn {
    caller: String,
    factory: String,
    pub(super) ty: String,
    package: Option<String>,
}

fn simple_name(text: &str) -> bool {
    !text.contains('.') && crate::domain::code_call_targets::java_name_path(text)
}

fn owner_package(identity: &str) -> Option<&str> {
    let (package, class) = identity.strip_prefix("java|")?.split_once('|')?;
    let name = class.split('@').next()?;
    (simple_name(name)
        && (package.is_empty() || crate::domain::code_call_targets::java_name_path(package)))
    .then_some(package)
}

/// At most 32 pairs. The JSON input drives two primary key lookups per pair,
/// so the number of methods elsewhere in the scope does not affect this step.
pub(super) fn check_owners(
    connection: &rusqlite::Connection,
    status: &super::CodeRepositoryStatus,
    contexts: &mut Vec<AmbiguousCalleeContext>,
) -> Result<(), super::StorageError> {
    let pairs = contexts
        .iter()
        .enumerate()
        .filter_map(|(index, context)| {
            let chain = context.java_return.as_ref()?;
            Some((index, &chain.caller, &chain.factory))
        })
        .collect::<Vec<_>>();
    if pairs.is_empty() {
        return Ok(());
    }
    let mut statement = super::prepare_code_search_statement(
        connection,
        "SELECT json_extract(pair.value, '$[0]'), factory.type_owner_identity
         FROM json_each(?1) AS pair
         CROSS JOIN code_repository_symbols caller
         CROSS JOIN code_repository_symbols factory
         WHERE caller.source_scope = ?2 AND factory.source_scope = ?2
           AND caller.symbol_snapshot_id = json_extract(pair.value, '$[1]')
           AND factory.symbol_snapshot_id = json_extract(pair.value, '$[2]')
           AND caller.file_id = factory.file_id
           AND caller.language_id = 'java' AND factory.language_id = 'java'
           AND caller.type_owner_identity = factory.type_owner_identity
           AND json_extract(caller.type_owner_json, '$.relation') = 'direct_member'
           AND json_extract(factory.type_owner_json, '$.relation') = 'direct_member'
           AND json_extract(caller.type_owner_json, '$.resolution_state') = 'resolved'
           AND json_extract(factory.type_owner_json, '$.resolution_state') = 'resolved'",
    )?;
    let encoded = serde_json::json!(pairs).to_string();
    let mut rows = statement.query(rusqlite::params![encoded, super::required_scope(status)?])?;
    while let Some(row) = rows.next()? {
        let index: usize = row.get(0)?;
        let identity: String = row.get(1)?;
        if let Some(chain) = contexts
            .get_mut(index)
            .and_then(|context| context.java_return.as_mut())
        {
            chain.package = owner_package(&identity).map(str::to_owned);
        }
    }
    contexts.retain(|context| {
        context
            .java_return
            .as_ref()
            .is_none_or(|ty| ty.package.is_some())
    });
    Ok(())
}

/// Restrict display-signature matching to a simple return type with optional
/// plain type arguments. Qualified names, wildcards and nested types abstain.
fn returned_type<'a>(signature: &'a str, method: &str) -> Option<&'a str> {
    if signature.len() > 1024 {
        return None;
    }
    let (prefix, args) = signature.rsplit_once('(')?;
    let mut words = prefix.split_ascii_whitespace().rev();
    if words.next()? != method || !args.trim_start().starts_with(')') {
        return None;
    }
    let result = words.next()?;
    let name = if let Some((name, tail)) = result.split_once('<') {
        if !tail.strip_suffix('>')?.split(',').all(simple_name) {
            return None;
        }
        name
    } else {
        result
    };
    simple_name(name).then_some(result)
}

pub(super) fn chained_receivers(
    rows: &[CallRow],
) -> impl Iterator<Item = (&CallRow, Option<FactoryReturn>)> {
    rows.iter()
        .filter(|row| {
            row.language_id == "java"
                && row.resolution_state == "unresolved"
                && row.callee_symbol_snapshot_id.is_none()
                && row
                    .target_hint
                    .as_deref()
                    .is_some_and(|hint| hint.contains("()."))
        })
        .take(super::AMBIGUOUS_CALLEE_CONTEXT_LIMIT)
        .filter_map(|site| {
            let member = &site.callee_name;
            let name = site
                .target_hint
                .as_deref()?
                .strip_suffix(member)?
                .strip_suffix("().")?;
            if !simple_name(name) || !simple_name(member) {
                return None;
            }
            let class = site
                .caller_canonical_symbol_id
                .as_deref()?
                .rsplit_once('.')?
                .0;
            let start = site.byte_range.as_ref()?.start;
            let caller = site.caller_symbol_snapshot_id.as_deref()?;
            // Both rows came from this snapshot's bounded, filtered call read.
            // The three bytes between the identifiers must be the "()." above.
            let mut adjacent = rows.iter().filter(|row| {
                row.file_id == site.file_id
                    && row.path == site.path
                    && row.language_id == "java"
                    && row.caller_symbol_snapshot_id.as_deref() == Some(caller)
                    && row.callee_name == name
                    && row.resolution_state == "resolved"
                    && row.callee_symbol_snapshot_id.is_some()
                    && row
                        .callee_canonical_symbol_id
                        .as_deref()
                        .and_then(|id| id.rsplit_once('.'))
                        == Some((class, name))
                    && row
                        .byte_range
                        .as_ref()
                        .and_then(|span| span.end.checked_add(3))
                        == Some(start)
            });
            let factory = adjacent.next()?;
            if adjacent.next().is_some() {
                return None;
            }
            let contract = returned_type(factory.callee_signature.as_deref()?, name)?;
            Some((
                site,
                Some(FactoryReturn {
                    caller: caller.to_owned(),
                    factory: factory.callee_symbol_snapshot_id.clone()?,
                    ty: contract.to_owned(),
                    package: None,
                }),
            ))
        })
}

pub(super) fn visible_contract(
    context: &AmbiguousCalleeContext,
    candidates: &[CalleeImplementationCandidate],
) -> bool {
    let Some(ty) = &context.java_return else {
        return true;
    };
    let contract = ty.ty.split('<').next().unwrap_or_default();
    candidates.iter().any(|candidate| {
        candidate.language_id == "java"
            && candidate.java_owner_id.as_deref().and_then(owner_package) == ty.package.as_deref()
            && candidate.name == context.callee_name
            && (candidate.path == context.path || same_parent_path(&candidate.path, &context.path))
            && candidate
                .java_owner_header
                .as_deref()
                .is_some_and(|header| {
                    let mut words = header.split_ascii_whitespace();
                    words.any(|word| word == "interface")
                        && words.next().and_then(|word| word.split(['<', '{']).next())
                            == Some(contract)
                })
    })
}

/// Require evidence from both the owning class and the member. A common
/// name, a matching directory or a method body by itself is insufficient.
pub(super) fn is_override(
    candidate: &CalleeImplementationCandidate,
    contract: &FactoryReturn,
) -> bool {
    let Some(header) = candidate.java_owner_header.as_deref() else {
        return false;
    };
    let mut words = header.split_ascii_whitespace();
    candidate.java_owner_id.as_deref().and_then(owner_package) == contract.package.as_deref()
        && words.any(|word| word == "class")
        && words.any(|word| word == "implements")
        && words.next().map(|ty| ty.trim_end_matches(['{', ','])) == Some(contract.ty.as_str())
        && candidate
            .signature
            .split_ascii_whitespace()
            .any(|word| word == "@Override")
        && candidate.signature.contains('{')
}

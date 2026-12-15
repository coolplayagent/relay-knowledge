//! Rust path calls need an owner. Preserve qualified source even when a
//! dependency, generic parameter, or trait implementation is outside the file.

use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
};

use tree_sitter::Node;

use crate::domain::{
    CodeTypeOwner, RepositoryCodeReferenceRecord, RepositoryCodeSymbolRecord,
    code_call_targets::cross_language_call_leaf,
};

const MAX_PATH_BYTES: usize = 256;
const MAX_ANCESTORS: usize = 128;
const MAX_SCOPE_ITEMS: usize = 128;

/// Different inherent impls can define the same member on specializations.
/// Retain ambiguity instead of relying on iteration order.
#[derive(Default)]
pub(super) struct RustMembers<'a> {
    unique: BTreeMap<(&'a str, &'a str), Option<&'a str>>,
    short_names: BTreeSet<(&'a str, &'a str)>,
    shadows: BTreeMap<usize, Option<BTreeSet<&'a str>>>,
}

impl<'a> RustMembers<'a> {
    pub(super) fn collect(symbols: &'a [RepositoryCodeSymbolRecord]) -> Self {
        let mut members = Self::default();
        for symbol in symbols {
            if let Some(owner) = symbol.type_owner.as_ref()
                && owner.basis.as_deref() == Some("rust_impl")
                && owner.relation == "direct_member"
                && owner.resolution_state.as_deref() == Some("resolved")
                && matches!(symbol.kind.as_str(), "method" | "function")
            {
                let leaf = owner.target_hint.rsplit('.').next().unwrap_or_default();
                members.short_names.insert((leaf, &symbol.name));
                members
                    .unique
                    .entry((&owner.target_hint, &symbol.name))
                    .and_modify(|target| *target = None)
                    .or_insert(Some(&symbol.symbol_snapshot_id));
            }
        }
        members
    }

    pub(super) fn bind(
        &mut self,
        selector: Node<'_>,
        content: &'a str,
        reference: &mut RepositoryCodeReferenceRecord,
        work: &mut usize,
        lexical_owner: impl FnOnce(&mut usize) -> Option<&'a CodeTypeOwner>,
    ) {
        *work += 1;
        let path = &content[selector.byte_range()];
        if path.len() <= MAX_PATH_BYTES {
            reference.target_hint = Some(path.to_owned());
            if cross_language_call_leaf(path, &reference.path).is_some() {
                // Existing foreign-call resolution needs the complete prefix.
                reference.name = path.to_owned();
                return;
            }
        } else {
            let member = if reference.name.len() <= MAX_PATH_BYTES {
                &reference.name
            } else {
                "<member>"
            };
            reference.target_hint = Some(format!("<complex receiver>::{member}"));
        }
        // Both snapshot and durable resolution preserve extracted receiver
        // evidence instead of retrying a bare-name match during finalization.
        reference.confidence_tier = "extracted".into();
        if self.unique.is_empty() || selector.has_error() || path.len() > MAX_PATH_BYTES {
            return;
        }
        let Some(receiver) = selector.child_by_field_name("path") else {
            return;
        };
        if receiver.kind() != "identifier" || receiver.start_byte() != selector.start_byte() {
            return;
        }
        let name = &content[receiver.byte_range()];
        let owner = if name == "Self" {
            lexical_owner(work)
                .filter(|owner| {
                    owner.basis.as_deref() == Some("rust_impl") && owner.relation == "direct_member"
                })
                .map(|owner| Cow::Borrowed(owner.target_hint.as_str()))
        } else if self.short_names.contains(&(name, reference.name.as_str())) {
            self.local_type(selector, name, content, work)
        } else {
            None
        };
        if let Some(owner) = owner
            && let Some(Some(id)) = self.unique.get(&(owner.as_ref(), reference.name.as_str()))
        {
            reference.target_symbol_snapshot_id = Some((*id).into());
            reference.resolution_state = "resolved".into();
            reference.confidence_basis_points = 10_000;
            reference.confidence_tier = "exact".into();
        }
    }

    /// Match declarations in the same lexical module. Check each block's
    /// imports and shadowing declarations at most once for the entire file.
    fn local_type(
        &mut self,
        mut node: Node<'_>,
        name: &'a str,
        content: &'a str,
        work: &mut usize,
    ) -> Option<Cow<'a, str>> {
        let mut modules = Vec::new();
        let mut bytes = name.len();
        for _ in 0..MAX_ANCESTORS {
            *work += 1;
            node = node.parent()?;
            let scope = match node.kind() {
                "source_file" if modules.is_empty() => return Some(Cow::Borrowed(name)),
                "source_file" => {
                    modules.reverse();
                    modules.push(name);
                    return Some(Cow::Owned(modules.join(".")));
                }
                "mod_item" => {
                    let module = &content[node.child_by_field_name("name")?.byte_range()];
                    bytes += module.len() + 1;
                    if bytes > MAX_PATH_BYTES {
                        return None;
                    }
                    modules.push(module);
                    continue;
                }
                "block" => node,
                "function_item" | "impl_item" | "trait_item" | "function_signature_item" => {
                    let Some(params) = node.child_by_field_name("type_parameters") else {
                        continue;
                    };
                    params
                }
                _ => continue,
            };
            let names = self
                .shadows
                .entry(scope.id())
                .or_insert_with(|| shadowing_names(scope, content, work));
            if names.as_ref()?.contains(name) {
                return None;
            }
        }
        None
    }
}

fn shadowing_names<'a>(
    scope: Node<'_>,
    content: &'a str,
    work: &mut usize,
) -> Option<BTreeSet<&'a str>> {
    if scope.named_child_count() > MAX_SCOPE_ITEMS {
        return None;
    }
    let mut names = BTreeSet::new();
    let mut cursor = scope.walk();
    for item in scope.named_children(&mut cursor) {
        *work += 1;
        match item.kind() {
            "use_declaration" | "extern_crate_declaration" => return None,
            "type_parameter" | "type_item" | "struct_item" | "enum_item" | "union_item"
            | "mod_item" | "trait_item" => {
                names.insert(&content[item.child_by_field_name("name")?.byte_range()]);
            }
            _ => {}
        }
    }
    Some(names)
}

#[cfg(test)]
#[path = "rust_receivers_tests.rs"]
mod tests;

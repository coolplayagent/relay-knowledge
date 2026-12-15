//! Owns cross-language call-target candidate and callable-definition policy.

mod native;
pub(crate) use native::NativeTargets;
mod java;
pub(crate) use java::{java_name_path, java_source_path, java_static_target};

/// Offsets always refer to the unfiltered group for the original symbol name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CallTargetMatch {
    Missing,
    Unique(usize),
    Ambiguous,
}

impl CallTargetMatch {
    /// Resolve a value call in a single pass with constant auxiliary space.
    /// Bang macros are bound from syntax, never from this name index. Native
    /// preprocessor macros remain callable from non-Rust sources.
    pub(crate) fn select_value<'a>(
        path: &str,
        symbols: impl Iterator<Item = (&'a str, &'a str, &'a str, &'a str)>,
    ) -> Self {
        let rust = rust_source_path(path);
        let mut local = Self::Missing;
        let mut definitions = Self::Missing;
        let mut callable = Self::Missing;
        for (index, (language, kind, signature, target_path)) in symbols.enumerate() {
            if !callable_target_symbol_kind(kind)
                || (kind == "macro" && (rust || language == "rust"))
            {
                continue;
            }
            callable.include(index);
            if target_path == path {
                local.include(index);
            }
            if !callable_declaration_symbol(kind, signature) {
                definitions.include(index);
            }
            if local == Self::Ambiguous && definitions == Self::Ambiguous {
                return Self::Ambiguous;
            }
        }
        match (local, definitions) {
            (Self::Unique(_), _) => local,
            (_, Self::Missing) => callable,
            _ => definitions,
        }
    }

    fn include(&mut self, index: usize) {
        *self = match self {
            Self::Missing => Self::Unique(index),
            Self::Unique(_) | Self::Ambiguous => Self::Ambiguous,
        };
    }
}

pub(crate) fn call_target_name_candidates(name: &str, path: &str) -> Vec<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut candidates = vec![trimmed.to_owned()];
    if let Some(leaf) = cross_language_call_leaf(trimmed, path)
        && leaf != trimmed
    {
        candidates.push(leaf.to_owned());
    }
    candidates
}

pub(crate) fn materialized_call_name<'a>(
    resolved_name: Option<&'a str>,
    reference_name: &'a str,
    target_hint: Option<&'a str>,
) -> &'a str {
    if let Some(resolved_name) = resolved_name {
        return resolved_name;
    }
    // A qualified lookup identity can prepend a package or namespace to the
    // receiver written in source. Keep that source-facing name, while a field
    // call's longer receiver expression remains only a target hint.
    if let Some(hint) = target_hint
        && !hint.is_empty()
        && let Some(prefix) = reference_name.strip_suffix(hint)
        && (prefix.ends_with('.') || prefix.ends_with("::"))
    {
        return hint;
    }
    reference_name
}

pub(crate) fn callable_target_symbol_kind(kind: &str) -> bool {
    matches!(
        kind,
        "class" | "constructor" | "function" | "function_declaration" | "macro" | "method"
    )
}

pub(crate) fn callable_definition_symbol(kind: &str, signature: &str) -> bool {
    callable_target_symbol_kind(kind) && !callable_declaration_symbol(kind, signature)
}

fn callable_declaration_symbol(kind: &str, signature: &str) -> bool {
    kind == "function_declaration" || signature_only_callable(kind, signature)
}

fn signature_only_callable(kind: &str, signature: &str) -> bool {
    matches!(kind, "constructor" | "function" | "method")
        && signature.trim_end().ends_with(';')
        && !contains_top_level_body_block(signature)
}

fn contains_top_level_body_block(signature: &str) -> bool {
    let mut parenthesis_depth = 0_u16;
    let mut bracket_depth = 0_u16;
    for character in signature.chars() {
        match character {
            '(' => parenthesis_depth = parenthesis_depth.saturating_add(1),
            ')' => parenthesis_depth = parenthesis_depth.saturating_sub(1),
            '[' => bracket_depth = bracket_depth.saturating_add(1),
            ']' => bracket_depth = bracket_depth.saturating_sub(1),
            '{' if parenthesis_depth == 0 && bracket_depth == 0 => return true,
            _ => {}
        }
    }
    false
}

pub(crate) fn cross_language_call_leaf<'a>(name: &'a str, path: &str) -> Option<&'a str> {
    if let Some((prefix, leaf)) = name.rsplit_once('.')
        && simple_identifier(leaf)
    {
        if prefix == "C" && go_source_path(path) {
            return Some(leaf);
        }
        if prefix != "C" && simple_identifier(prefix) && foreign_member_prefix(prefix) {
            return Some(leaf);
        }
    }
    if let Some((prefix, leaf)) = name.rsplit_once("::")
        && foreign_member_prefix(prefix)
        && simple_identifier(leaf)
    {
        return Some(leaf);
    }
    None
}

fn foreign_member_prefix(prefix: &str) -> bool {
    let prefix_leaf = prefix
        .rsplit(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .find(|term| !term.is_empty())
        .unwrap_or(prefix);
    matches!(prefix_leaf, "bindings" | "ffi" | "libc")
        || prefix_leaf
            .strip_suffix("_sys")
            .is_some_and(|crate_name| !crate_name.is_empty())
}

pub(crate) fn rust_source_path(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("rs"))
}

pub(crate) fn go_source_path(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("go"))
}

pub(crate) fn simple_identifier(value: &str) -> bool {
    let mut characters = value.chars();
    characters
        .next()
        .is_some_and(|character| character == '_' || character.is_ascii_alphabetic())
        && characters.all(|character| character == '_' || character.is_ascii_alphanumeric())
}

#[cfg(test)]
mod mod_tests;

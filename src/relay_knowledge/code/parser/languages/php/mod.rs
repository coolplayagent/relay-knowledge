mod node_kinds;

use super::super::nodes::{SyntaxRange, node_text, syntax_range};
pub(in crate::code::parser) use node_kinds::definition_kind;
use tree_sitter::Node;

/// A variadic placeholder obtains a callable. A variadic unpacking supplies
/// arguments to a real invocation and must still contribute a call edge.
pub(in crate::code::parser) fn first_class_callable(node: Node<'_>) -> bool {
    let Some(arguments) = node.child_by_field_name("arguments") else {
        return false;
    };
    let mut cursor = arguments.walk();
    arguments
        .named_children(&mut cursor)
        .take(16)
        .find(|n| !n.is_extra())
        .is_some_and(|n| n.kind() == "variadic_placeholder")
}

/// The final name is the searchable token. Its parent retains the complete
/// namespace for the target hint even when the prefix is only a root slash.
pub(in crate::code::parser) fn qualified_leaf(function: Node<'_>) -> Option<Node<'_>> {
    if !matches!(function.kind(), "qualified_name" | "relative_name") {
        return None;
    }
    let last = function.named_child_count().checked_sub(1)?;
    let leaf = function.named_child(u32::try_from(last).ok()?)?;
    (leaf.kind() == "name" && !leaf.is_missing()).then_some(leaf)
}

/// The tags query handles qualified and variable functions and ordinary
/// member calls. Fill plain, namespace-relative and nullsafe selectors.
pub(super) fn manual_call(content: &str, node: Node<'_>) -> Option<(String, SyntaxRange)> {
    let field = match node.kind() {
        "function_call_expression" => "function",
        "nullsafe_member_call_expression" => "name",
        _ => return None,
    };
    let name = node.child_by_field_name(field)?;
    let name = if name.kind() == "relative_name" {
        qualified_leaf(name)?
    } else {
        name
    };
    if name.kind() != "name" || name.is_missing() || first_class_callable(node) {
        return None;
    }
    Some((node_text(content, name), syntax_range(name)))
}

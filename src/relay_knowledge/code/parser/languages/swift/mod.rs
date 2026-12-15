mod node_kinds;

use super::super::nodes::{SyntaxRange, node_text, syntax_range};
pub(in crate::code::parser) use node_kinds::definition_kind;
use tree_sitter::Node;

/// The grammar can place the call suffix outside a binary expression.
/// Follow only the operand adjacent to the suffix. Searching all descendants
/// would include an earlier call, an argument or a generic type parameter.
pub(super) fn manual_call(content: &str, node: Node<'_>) -> Option<(String, SyntaxRange)> {
    let mut selector = match node.kind() {
        "call_expression" => node.named_child(0)?,
        "constructor_expression" => node.child_by_field_name("constructed_type")?,
        _ => return None,
    };
    for _ in 0..16 {
        selector = match selector.kind() {
            "simple_identifier" | "type_identifier" if !selector.is_missing() => {
                return Some((node_text(content, selector), syntax_range(selector)));
            }
            "navigation_expression" | "navigation_suffix" => {
                selector.child_by_field_name("suffix")?
            }
            "tuple_expression" if selector.named_child_count() == 1 => selector.named_child(0)?,
            "user_type" if selector.named_child_count() <= 32 => {
                let mut cursor = selector.walk();
                selector
                    .named_children(&mut cursor)
                    .filter(|child| child.kind() == "type_identifier")
                    .last()?
            }
            _ => selector.child_by_field_name("rhs")?,
        };
    }
    None
}

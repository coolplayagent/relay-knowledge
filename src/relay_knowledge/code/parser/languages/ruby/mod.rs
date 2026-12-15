mod imports;
mod node_kinds;

pub(in crate::code::parser) use imports::line_imports;
pub(in crate::code::parser) use node_kinds::definition_kind;

use super::super::nodes::{SyntaxRange, syntax_range};
use std::collections::HashSet;
use tree_sitter::Node;

/// Ruby's tags query expects a locals pass for unqualified identifiers.
/// Record bindings during the existing source-order traversal. A block can
/// read outer names, while a method or class starts a new lexical scope.
#[derive(Default)]
pub(in crate::code::parser) struct LocalBindings<'source> {
    names: HashSet<(usize, &'source str)>,
}

impl<'source> LocalBindings<'source> {
    pub(in crate::code::parser) fn bare_call(
        &mut self,
        content: &'source str,
        node: Node<'_>,
    ) -> Option<(String, SyntaxRange)> {
        if node.kind() != "identifier" || node.is_missing() {
            return None;
        }
        let parent = node.parent()?;
        let binding = match parent.kind() {
            // Explicit sends are captured by the method field in the tags query.
            "call" | "alias" | "setter" | "undef" | "scope_resolution" => return None,
            "method" | "singleton_method" if parent.child_by_field_name("body") != Some(node) => {
                return None;
            }
            "block_parameters"
            | "block_parameter"
            | "destructured_parameter"
            | "hash_splat_parameter"
            | "lambda_parameters"
            | "method_parameters"
            | "splat_parameter"
            | "left_assignment_list"
            | "rest_assignment"
            | "destructured_left_assignment"
            | "exception_variable" => true,
            "keyword_parameter" | "optional_parameter" => {
                parent.child_by_field_name("name") == Some(node)
            }
            "assignment" | "operator_assignment" => {
                parent.child_by_field_name("left") == Some(node)
            }
            "for" => parent.child_by_field_name("pattern") == Some(node),
            _ => false,
        };
        let name = content.get(node.byte_range())?;
        if matches!(name, "__FILE__" | "__LINE__" | "__ENCODING__") {
            return None;
        }
        let mut ancestor = parent;
        for _ in 0..64 {
            let inherited = match ancestor.kind() {
                "lambda" | "block" | "do_block" => true,
                "program" | "method" | "singleton_method" | "class" | "singleton_class"
                | "module" => false,
                _ => {
                    ancestor = ancestor.parent()?;
                    continue;
                }
            };
            if binding {
                self.names.insert((ancestor.id(), name));
                return None;
            }
            if self.names.contains(&(ancestor.id(), name)) {
                return None;
            }
            if !inherited {
                return Some((name.to_owned(), syntax_range(node)));
            }
            ancestor = ancestor.parent()?;
        }
        None
    }
}

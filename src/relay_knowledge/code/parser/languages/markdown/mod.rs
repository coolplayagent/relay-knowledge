//! Local Markdown link extraction and path normalization.

use tree_sitter::{Node, Parser};

use crate::domain::{local_markdown_target, parse_markdown_inline};

use super::super::nodes::{SyntaxRange, node_text, push_children_reverse, syntax_range};

pub(in crate::code::parser) fn imports(
    content: &str,
    node: Node<'_>,
) -> Vec<(String, SyntaxRange)> {
    match node.kind() {
        "inline" => inline_imports(content, node),
        "link_reference_definition" => reference_import(content, node).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn inline_imports(content: &str, inline: Node<'_>) -> Vec<(String, SyntaxRange)> {
    let Some(source) = content.get(inline.start_byte()..inline.end_byte()) else {
        return Vec::new();
    };
    // Both inline links and Markdown images require a bracket. Avoid
    // constructing an inline parser for every paragraph of plain text.
    if !source.contains('[') {
        return Vec::new();
    }
    let mut parser = Parser::new();
    if parser
        .set_language(&tree_sitter_md::INLINE_LANGUAGE.into())
        .is_err()
    {
        return Vec::new();
    }
    let Some(tree) = parse_markdown_inline(&mut parser, source) else {
        return Vec::new();
    };
    let mut imports = Vec::new();
    let mut stack = Vec::new();
    push_children_reverse(tree.root_node(), &mut stack);
    while let Some(current) = stack.pop() {
        if matches!(current.kind(), "inline_link" | "image")
            && let Some(destination) = direct_named_child_of_kind(current, "link_destination")
            && let Some(module) = local_markdown_target(&node_text(source, destination))
        {
            imports.push((module, offset_range(inline, destination)));
        }
        push_children_reverse(current, &mut stack);
    }

    imports
}

fn reference_import(content: &str, node: Node<'_>) -> Option<(String, SyntaxRange)> {
    let destination = direct_named_child_of_kind(node, "link_destination")?;
    let module = local_markdown_target(&node_text(content, destination))?;

    Some((module, syntax_range(destination)))
}

fn direct_named_child_of_kind<'tree>(root: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    (0..root.named_child_count()).find_map(|index| {
        let child = root.named_child(u32::try_from(index).ok()?)?;
        (child.kind() == kind).then_some(child)
    })
}

fn offset_range(parent: Node<'_>, child: Node<'_>) -> SyntaxRange {
    SyntaxRange {
        byte_start: parent.start_byte() + child.start_byte(),
        byte_end: parent.start_byte() + child.end_byte(),
        line_start: parent.start_position().row + child.start_position().row + 1,
        line_end: parent.start_position().row + child.end_position().row + 1,
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

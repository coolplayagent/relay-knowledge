//! Bang invocations and ordinary calls have separate namespaces in Rust.
//! Track only textual bindings encountered during the existing source-order
//! walk. Imports, expansion, and paths require evidence beyond this file.

use std::collections::BTreeMap;

use tree_sitter::Node;

use super::{
    CodeIndexError, FileParseContext, FileParseOutput, reference_record, syntax_range,
    upsert_reference,
};

const MAX_ANCESTORS: usize = 128;
const MAX_HINT_BYTES: usize = 256;
const MAX_LEADING_COMMENTS: usize = 32;

pub(super) struct MacroScopes<'a> {
    definitions: BTreeMap<usize, usize>,
    // A conditional or invalid definition prevents falling through to an
    // outer definition with the same spelling.
    visible: BTreeMap<(usize, &'a str), Option<usize>>,
}

impl<'a> MacroScopes<'a> {
    pub(super) fn new(output: &FileParseOutput) -> Self {
        let definitions = output
            .symbols
            .iter()
            .enumerate()
            .filter(|(_, symbol)| symbol.kind == "macro")
            .map(|(i, symbol)| (symbol.byte_range.start as usize, i))
            .collect();
        Self {
            definitions,
            visible: BTreeMap::new(),
        }
    }

    pub(super) fn define(&mut self, node: Node<'_>, content: &'a str) {
        let (Some(scope), Some(name)) = (node.parent(), node.child_by_field_name("name")) else {
            return;
        };
        let index = self
            .definitions
            .get(&node.start_byte())
            .copied()
            .filter(|_| !node.has_error() && unconditional(node));
        self.visible
            .insert((scope.id(), &content[name.byte_range()]), index);
    }

    pub(super) fn record(
        &self,
        context: &FileParseContext<'a>,
        node: Node<'_>,
        output: &mut FileParseOutput,
    ) -> Result<(), CodeIndexError> {
        let Some(path) = node.child_by_field_name("macro") else {
            return Ok(());
        };
        let Some(leaf) = (match path.kind() {
            "identifier" => Some(path),
            "scoped_identifier" => path.child_by_field_name("name"),
            _ => None,
        })
        .filter(|leaf| leaf.kind() == "identifier" && !leaf.is_missing()) else {
            return Ok(());
        };
        let name = &context.content[leaf.byte_range()];
        let mut call = reference_record(context, name, "call", &syntax_range(leaf))?;
        call.target_hint = Some(if path.byte_range().len() < MAX_HINT_BYTES {
            format!("{}!", &context.content[path.byte_range()])
        } else {
            "<macro>!".to_owned()
        });
        // Both snapshot construction and durable finalization preserve this
        // tier instead of retrying an unrelated function by its bare name.
        call.confidence_tier = "extracted".into();
        if path == leaf
            && !node.has_error()
            && let Some(index) = self.textual_target(node, name)
            && let Some(symbol) = output.symbols.get(index)
            && symbol.kind == "macro"
            && symbol.name == name
        {
            call.target_symbol_snapshot_id = Some(symbol.symbol_snapshot_id.clone());
            call.resolution_state = "resolved".into();
            call.confidence_tier = "exact".into();
            call.confidence_basis_points = 10_000;
        }
        upsert_reference(output, call);
        Ok(())
    }

    fn textual_target(&self, mut node: Node<'_>, name: &str) -> Option<usize> {
        if self.visible.is_empty() {
            return None;
        }
        for _ in 0..MAX_ANCESTORS {
            node = node.parent()?;
            if let Some(index) = self.visible.get(&(node.id(), name)) {
                return *index;
            }
        }
        None
    }
}

fn unconditional(mut node: Node<'_>) -> bool {
    for _ in 0..=MAX_LEADING_COMMENTS {
        let Some(previous) = node.prev_named_sibling() else {
            return true;
        };
        match previous.kind() {
            "attribute_item" => return false,
            "line_comment" | "block_comment" => node = previous,
            _ => return true,
        }
    }
    false
}

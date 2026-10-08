use crate::{
    common::{state::Doc, util::position_to_point},
    language::{type_context::TypeContext, type_system::types},
};
use lsp_types::{CompletionItem, CompletionList, CompletionParams};
use tree_sitter::Point;

pub fn compute_completions(doc: &Doc, params: CompletionParams) -> CompletionList {
    let mut items = vec![];
    if let Ok(point) = position_to_point(params.text_document_position_params.position) {
        let root_node = doc.tree.root_node();
        let type_context = TypeContext::default(); // TODO: this needs to be updated when i add variables
        if params
            .context
            .and_then(|c| c.trigger_character)
            .map(|c| c == ".")
            .unwrap_or(false)
        {
            let before_point = Point::new(point.row, point.column.max(1) - 1);
            if let Some(new_node) = root_node.named_descendant_for_point_range(before_point, point)
                && new_node.is_error()
            {
                let mut b = new_node.end_byte().max(1) - 1;
                while b > 0 && doc.body[b - 1..b].trim().is_empty() {
                    b -= 1;
                }
                if b > 0
                    && let Some(before_node) = root_node.named_descendant_for_byte_range(b - 1, b)
                    && before_node.end_byte() <= new_node.start_byte()
                    && let Ok(before_type) = types(before_node, &doc.body, &type_context)
                {
                    // just typed "." after a term of type before_type, so suggesting extensions
                    // TODO: there is also a case where the user is picking up typing an extension
                    // that is already started, so the trigger character is not ".", we can backtrack
                    // and see that there is a "." and before that a term of some type, and then suggest
                    // completions from that (label should show whole extension name but accepting just the remaining characters)

                    let mut item = CompletionItem::default();
                    item.label = format!("{}", before_node.kind());
                    items.push(item);
                    for (name, sig) in type_context.extensions_for_type(before_type) {
                        let mut item = CompletionItem::default();
                        item.label = format!("{}(…)", name);
                        item.insert_text_format = Some(lsp_types::InsertTextFormat::Snippet);
                        // https://microsoft.github.io/language-server-protocol/specifications/lsp/3.18/specification/#insertTextFormat
                        let args_snippet: Vec<String> = sig
                            .args
                            .iter()
                            .enumerate()
                            .map(|(i, arg_type)| format!("${{{}:{}}}", i + 1, arg_type))
                            .collect();
                        item.insert_text = Some(format!("{}({})", name, args_snippet.join(", ")));
                        item.kind = Some(lsp_types::CompletionItemKind::Method);
                        items.push(item);
                    }
                }
            }
        } else {
            // TODO: suggest things that are valid in this scope with the current type context
            let mut item = CompletionItem::default();
            item.label = format!("its happening");
            items.push(item);
        }
    }

    // TODO: when suggesting functions fill out named? argument placeholders and place cursor inside

    lsp_types::CompletionList {
        is_incomplete: false,
        item_defaults: None,
        apply_kind: None,
        items,
    }
}

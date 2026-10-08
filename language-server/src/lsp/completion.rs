use crate::{
    common::{state::Doc, util::position_to_point},
    language::{
        type_context::TypeContext,
        type_system::{Type, types},
    },
};
use lsp_types::{CompletionItem, CompletionList, CompletionParams};
use tree_sitter::Point;

pub fn compute_completions(doc: &Doc, params: CompletionParams) -> CompletionList {
    let mut items = vec![];
    let root_node = doc.tree.root_node();
    let type_context = TypeContext::default(); // TODO: this needs to be updated when i add variables

    if let Ok(point) = position_to_point(params.text_document_position_params.position)
        && let Some(new_node) = root_node
            .named_descendant_for_point_range(Point::new(point.row, point.column.saturating_sub(1)), point)
        && params
            .context
            .and_then(|c| c.trigger_character)
            .map(|c| c == ".")
            .unwrap_or(new_node.kind() == "ext_name")
    {
        let mut b = if new_node.kind() == "ext_name" {
            new_node.start_byte()
        } else {
            new_node.end_byte()
        }
        .saturating_sub(1);
        while b > 0 && doc.body[b - 1..b].trim().is_empty() {
            b -= 1;
        }
        if b > 0
            && let Some(before_node) = root_node.named_descendant_for_byte_range(b - 1, b)
            && before_node.end_byte() <= new_node.start_byte()
            && let Ok(before_type) = types(before_node, &doc.body, &type_context)
        {
            // the user is likely writing an extension "term.e<cursor>"

            // let mut item = CompletionItem::default();
            // item.label = format!("{}", before_node.kind()); // debug node before extension
            // items.push(item);
            for (name, sig) in type_context.extensions_for_type(before_type) {
                let mut item = CompletionItem::default();
                item.label = format!("{}(…)", name);
                item.insert_text_format = Some(lsp_types::InsertTextFormat::Snippet);
                item.insert_text = Some(format!("{}({})", name, args_snippet(&sig.args)));
                item.kind = Some(lsp_types::CompletionItemKind::Method);
                items.push(item);
            }
        }
    }
    // TODO: completion for when writing an instrument key, recommend functions with type source after key arrow?
    // TODO: add trigger character "@" after that suggest files?
    else {
        for (labl, snip) in [("Inst {…}", "Inst {$1}"), ("Seq {…}", "Seq {$1}")] {
            let mut item = CompletionItem::default();
            item.label = format!("{}", labl);
            item.insert_text_format = Some(lsp_types::InsertTextFormat::Snippet);
            item.insert_text = Some(format!("{}", snip));
            item.kind = Some(lsp_types::CompletionItemKind::Constructor);
            items.push(item);

        }
        for (name, sig) in type_context.functions() {
            let mut item = CompletionItem::default();
            item.label = format!("{}(…)", name);
            item.insert_text_format = Some(lsp_types::InsertTextFormat::Snippet);
            item.insert_text = Some(format!("{}({})", name, args_snippet(&sig.args)));
            item.kind = Some(lsp_types::CompletionItemKind::Function);
            items.push(item);
        }
    }

    lsp_types::CompletionList {
        is_incomplete: false,
        item_defaults: None,
        apply_kind: None,
        items,
    }
}

fn args_snippet(args: &Vec<(String, Type)>) -> String {
    args.iter()
        .enumerate()
        .map(|(i, (name, _type))| format!("${{{}:{}}}", i + 1, name))
        .collect::<Vec<String>>()
        .join(", ")
}

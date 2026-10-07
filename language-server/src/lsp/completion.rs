use crate::{common::{state::Doc, util::position_to_point}, language::{type_context::TypeContext, type_system::types}};
use lsp_types::{CompletionList, CompletionParams};
use tree_sitter::Point;

pub fn compute_completions(doc: &Doc, params: CompletionParams) -> CompletionList {
    let mut labels = vec![];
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
                    labels.push(format!("{}", before_node.kind()));
                    for (name, _sig) in type_context.extensions_for_type(before_type) {
                        labels.push(format!("{}()", name));
                    }
                }
            }
        } else {
            // TODO: suggest things that are valid in this scope with the current type context
            labels.push(format!("its happening"));
        }
    }

    // TODO: when suggesting functions fill out named? argument placeholders and place cursor inside
    let items = labels.into_iter().map(|l| lsp_types::CompletionItem {
        label: l,
        label_details: None,
        kind: None,
        tags: None,
        detail: None,
        documentation: None,
        #[allow(deprecated)]
        deprecated: None,
        preselect: None,
        sort_text: None,
        filter_text: None,
        insert_text: None,
        insert_text_format: None,
        insert_text_mode: None,
        text_edit: None,
        text_edit_text: None,
        additional_text_edits: None,
        commit_characters: None,
        command: None,
        data: None,
    });

    lsp_types::CompletionList {
        is_incomplete: false,
        item_defaults: None,
        apply_kind: None,
        items: items.collect(),
    }
}

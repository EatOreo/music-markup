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
                    labels.push(format!("{}", before_node.kind()));
                    for (name, _sig) in type_context.extensions_for_type(before_type) {
                        labels.push(format!("{}()", name));
                    }
                }
            }
        } else {
            labels.push(format!("its happening"));
        }
    }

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

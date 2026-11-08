use crate::{
    common::{
        state::Doc,
        util::{position_to_point, range_convert},
    },
    language::{
        type_context::TypeContext,
        type_system::{Type, types},
    },
};
use lsp_types::{
    Command, CompletionItem, CompletionItemLabelDetails, CompletionList, CompletionParams, TextEdit,
};
use tree_sitter::Point;

pub fn compute_completions(doc: &Doc, params: CompletionParams) -> CompletionList {
    let mut items = vec![];
    let root_node = doc.tree.root_node();
    let type_context = TypeContext::new(); // TODO: this needs to be updated when i add variables
    let trigger_character = params.context.and_then(|c| c.trigger_character);

    let mut suggest_general_completions = true;

    if let Ok(point) = position_to_point(params.text_document_position_params.position)
        && let Some(new_node) = root_node.named_descendant_for_point_range(
            Point::new(point.row, point.column.saturating_sub(1)),
            point,
        )
    {
        let in_ext_name = new_node.kind() == "ext_name";
        if trigger_character.as_ref().is_some_and(|c| c == ".") || in_ext_name {
            let mut b = if in_ext_name {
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
                    items.push(CompletionItem {
                        label: format!("{}(…)", name),
                        label_details: Some(CompletionItemLabelDetails {
                            detail: None,
                            description: Some(fun_display_details(&sig.args, &sig.returns)),
                        }),
                        insert_text_format: Some(lsp_types::InsertTextFormat::Snippet),
                        insert_text: Some(format!("{}({})", name, args_snippet(&sig.args))),
                        kind: Some(lsp_types::CompletionItemKind::Method),
                        ..Default::default()
                    });
                }
            }
            suggest_general_completions = false;
        }
        let in_file_path_str = new_node.kind() == "file_path_str";
        if (trigger_character.as_ref().is_some_and(|c| c == "@") || in_file_path_str)
            && let Some(base_path) = Some(params.text_document_position_params.text_document.uri)
                .filter(|u| u.scheme() == "file")
                .and_then(|u| u.to_file_path().ok())
                .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        {
            // TODO: check out how others for instance Typst does this filepath completions
            let mut base_pattern = format!("{}/", base_path.to_string_lossy());
            if in_file_path_str {
                base_pattern.push_str(&doc.body[new_node.byte_range()]);
            }
            // TODO: check cache of file_manager? in reality lsp should not access disk directly?
            for file in ["*.m4a", "*.mp3", "*.wav", "*.muma"] {
                // TODO: use https://docs.rs/globset/latest/globset/ instead (match multiple globs at once)?
                if let Ok(paths) = glob::glob(&format!("{}{}", base_pattern, file)) {
                    for path in paths {
                        if let Ok(path) = path
                            && let Ok(path) = path.strip_prefix(&base_path)
                        {
                            let mut item = CompletionItem {
                                label: format!("{}", path.to_string_lossy()),
                                kind: Some(lsp_types::CompletionItemKind::File),
                                ..Default::default()
                            };
                            if in_file_path_str && let Ok(range) = range_convert(new_node.range()) {
                                item.text_edit =
                                    Some(lsp_types::CompletionItemTextEdit::TextEdit(TextEdit {
                                        new_text: path.to_string_lossy().to_string(),
                                        range,
                                    }));
                            }
                            items.push(item);
                        }
                    }
                }
            }
            if let Ok(paths) = glob::glob(&format!("{}*", base_pattern)) {
                // dirs
                for path in paths {
                    if let Ok(path) = path
                        && path.is_dir()
                        && let Ok(path) = path.strip_prefix(&base_path)
                        && !path.is_empty()
                    {
                        let mut item = CompletionItem {
                            label: format!("{}/", path.to_string_lossy()),
                            kind: Some(lsp_types::CompletionItemKind::Folder),
                            ..Default::default()
                        };
                        if in_file_path_str && let Ok(range) = range_convert(new_node.range()) {
                            item.text_edit =
                                Some(lsp_types::CompletionItemTextEdit::TextEdit(TextEdit {
                                    new_text: format!("{}/", path.to_string_lossy()),
                                    range,
                                }));
                        }
                        // this is VSCODE EXCLUSIVE! vvv
                        // when accepting a folder immediately trigger another completion
                        item.command = Some(Command {
                            title: "Trigger another completion".into(),
                            command: "editor.action.triggerSuggest".into(),
                            arguments: None,
                            tooltip: None,
                        });
                        items.push(item);
                    }
                }
            }
            suggest_general_completions = false;
        }
    }
    // TODO: completion for when writing an instrument key, recommend functions with type source after key arrow?
    // completions to suggest in general
    if suggest_general_completions {
        for (labl, snip) in [("Inst {…}", "Inst {$1}"), ("Seq {…}", "Seq {$1}")] {
            items.push(CompletionItem {
                label: format!("{}", labl),
                insert_text_format: Some(lsp_types::InsertTextFormat::Snippet),
                insert_text: Some(format!("{}", snip)),
                kind: Some(lsp_types::CompletionItemKind::Constructor),
                ..Default::default()
            });
        }
        for (name, sig) in type_context.functions() {
            items.push(CompletionItem {
                label: format!("{}(…)", name),
                label_details: Some(CompletionItemLabelDetails {
                    detail: None,
                    description: Some(fun_display_details(&sig.args, &sig.returns)),
                }),
                insert_text_format: Some(lsp_types::InsertTextFormat::Snippet),
                insert_text: Some(format!("{}({})", name, args_snippet(&sig.args))),
                kind: Some(lsp_types::CompletionItemKind::Function),
                ..Default::default()
            });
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

fn fun_display_details(args: &Vec<(String, Type)>, returns: &Type) -> String {
    let mut arg_str = args
        .iter()
        .map(|(_, typ)| format!("{}", typ))
        .collect::<Vec<String>>()
        .join(", ");
    if args.len() != 1 {
        arg_str = format!("({})", arg_str);
    }
    format!("{} -> {}", arg_str, returns)
}

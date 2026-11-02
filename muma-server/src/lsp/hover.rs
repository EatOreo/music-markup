use crate::{
    common::{
        state::Doc,
        util::{position_to_point, range_convert},
    },
    language::{
        language::{Beat, NodeWrap, Term},
        type_context::TypeContext,
        type_system::{Type, types},
    },
};
use lsp_types::{Hover, HoverParams};

pub fn compute_hover(doc: &Doc, params: HoverParams) -> Option<Hover> {
    let point = position_to_point(params.text_document_position_params.position).ok()?;
    let hover_node = doc
        .tree
        .root_node()
        .descendant_for_point_range(point, point)?;
    let mut node = hover_node;
    let type_context = TypeContext::default();
    loop {
        let Ok(term) = Term::try_from(node) else {
            if let Some(p) = node.parent()
                && p.kind() != "source_file"
            {
                node = p;
                continue;
            } else {
                break;
            }
        };
        match term {
            Term::FunctionApp(fun_app) => {
                if let Ok(name) = fun_app.name()
                    && let Some(sig) = type_context.function_get(name.value(&doc.body))
                {
                    return Some(Hover {
                        contents: lsp_types::Contents::MarkupContent(lsp_types::MarkupContent {
                            kind: lsp_types::MarkupKind::Markdown,
                            value: format!(
                                "`fun {}({}) -> {}`",
                                name.value(&doc.body),
                                args_details(&sig.args),
                                sig.returns
                            ),
                        }),
                        range: Some(range_convert(name.node.range()).ok()?),
                    });
                }
            }
            Term::ExtApp(ext_app) => {
                if let Ok(name) = ext_app.name()
                    && let Some(sig) = type_context.extension_get(name.value(&doc.body))
                {
                    return Some(Hover {
                        contents: lsp_types::Contents::MarkupContent(lsp_types::MarkupContent {
                            kind: lsp_types::MarkupKind::Markdown,
                            value: format!(
                                "`ext {}(self: {}, {}) -> {}`",
                                name.value(&doc.body),
                                sig.caller,
                                args_details(&sig.args),
                                sig.returns
                            ),
                        }),
                        range: Some(range_convert(name.node.range()).ok()?),
                    });
                }
            }
            Term::Sequence(seq) => {
                // TODO: maybe this logic should be in goto instead?
                if hover_node.kind() == "hit" {
                    let mut node = seq.node;
                    while let Some(parent) = node.parent()
                        && matches!(Term::try_from(parent), Ok(Term::SeqMix(_)) | Ok(Term::PlusOp(_)) | Ok(Term::MultOp(_)))
                    {
                        node = parent;
                    }
                    let nw = NodeWrap::<Beat>::new(hover_node);
                    if let Ok(Beat::Hit(hit)) = nw.hit(&doc.body)
                        && let Some(Term::SeqApp(seq_app)) =
                            node.parent().and_then(|p| Term::try_from(p).ok())
                        && let Ok(Term::Instrument(inst)) = seq_app.left().and_then(Term::try_from)
                    {
                        for key_node in inst.keys() {
                            if let Ok(key) = key_node.key(&doc.body)
                                && hit == key
                            {
                                return Some(Hover {
                                    contents: lsp_types::Contents::MarkupContent(
                                        lsp_types::MarkupContent {
                                            kind: lsp_types::MarkupKind::Markdown,
                                            value: format!("key hit `{}`", hit),
                                        },
                                    ),
                                    range: Some(range_convert(key_node.node.range()).ok()?),
                                });
                            }
                        }
                    }
                }
                let typ = types(seq.node, &doc.body, &type_context).ok()?;
                return Some(Hover {
                    contents: lsp_types::Contents::MarkupContent(lsp_types::MarkupContent {
                        kind: lsp_types::MarkupKind::Markdown,
                        value: format!("`{}`", typ),
                    }),
                    range: Some(range_convert(seq.node.range()).ok()?),
                });
            }
            Term::SeqMix(seq_mix) => {
                if doc.body[hover_node.byte_range()] == *"Seq" {
                    let typ = types(seq_mix.node, &doc.body, &type_context).ok()?;
                    return Some(Hover {
                        contents: lsp_types::Contents::MarkupContent(lsp_types::MarkupContent {
                            kind: lsp_types::MarkupKind::Markdown,
                            value: format!("`{}`", typ),
                        }),
                        range: Some(range_convert(seq_mix.node.range()).ok()?),
                    });
                }
            }
            Term::Instrument(inst) => {
                if doc.body[hover_node.byte_range()] == *"Inst" {
                    let typ = types(inst.node, &doc.body, &type_context).ok()?;
                    return Some(Hover {
                        contents: lsp_types::Contents::MarkupContent(lsp_types::MarkupContent {
                            kind: lsp_types::MarkupKind::Markdown,
                            value: format!("`{}`", typ),
                        }),
                        range: Some(range_convert(inst.node.range()).ok()?),
                    });
                }
            }
            Term::SeqApp(seq_app) => {
                let typ = types(seq_app.node, &doc.body, &type_context).ok()?;
                return Some(Hover {
                    contents: lsp_types::Contents::MarkupContent(lsp_types::MarkupContent {
                        kind: lsp_types::MarkupKind::Markdown,
                        value: format!("`{}`", typ),
                    }),
                    range: Some(range_convert(seq_app.node.range()).ok()?),
                });
            }
            Term::Float(float) => {
                if let Ok(value) = float.value(&doc.body) {
                    return Some(Hover {
                        contents: lsp_types::Contents::MarkupContent(lsp_types::MarkupContent {
                            kind: lsp_types::MarkupKind::Markdown,
                            value: format!("Float `{}`", value),
                        }),
                        range: Some(range_convert(float.node.range()).ok()?),
                    });
                }
            }
            Term::FilePath(file_path) => {
                if let Ok(value) = file_path.path(&doc.body) {
                    return Some(Hover {
                        contents: lsp_types::Contents::MarkupContent(lsp_types::MarkupContent {
                            kind: lsp_types::MarkupKind::Markdown,
                            value: format!("file path `{}`", value),
                        }),
                        range: Some(range_convert(file_path.node.range()).ok()?),
                    });
                }
            }
            Term::PlusOp(plus) => {
                if doc.body[hover_node.byte_range()] == *"+" {
                    let typ = types(plus.node, &doc.body, &type_context).ok()?;
                    return Some(Hover {
                        contents: lsp_types::Contents::MarkupContent(lsp_types::MarkupContent {
                            kind: lsp_types::MarkupKind::Markdown,
                            value: format!("`{}`", typ),
                        }),
                        range: Some(range_convert(plus.node.range()).ok()?),
                    });
                }
            }
            Term::MultOp(mult) => {
                if doc.body[hover_node.byte_range()] == *"*" {
                    let typ = types(mult.node, &doc.body, &type_context).ok()?;
                    return Some(Hover {
                        contents: lsp_types::Contents::MarkupContent(lsp_types::MarkupContent {
                            kind: lsp_types::MarkupKind::Markdown,
                            value: format!("`{}`", typ),
                        }),
                        range: Some(range_convert(mult.node.range()).ok()?),
                    });
                }
            }
        }
        break;
    }
    None
}

fn args_details(args: &Vec<(String, Type)>) -> String {
    args.iter()
        .map(|(name, typ)| format!("{}: {}", name, typ))
        .collect::<Vec<String>>()
        .join(", ")
}

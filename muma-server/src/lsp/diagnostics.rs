use crate::{
    common::{state::Doc, util::range_convert},
    language::{parses::parses, type_context::TypeContext, type_system::types},
};
use crossbeam_channel::Sender;
use lsp_server::Message;
use lsp_types::{
    Diagnostic, Notification, PublishDiagnosticsNotification, PublishDiagnosticsParams, Uri,
};

pub fn compute_diagnostics(doc: &mut Doc) -> Vec<Diagnostic> {
    let root = doc.tree.root_node();
    let mut errors = vec![];
    parses(root, &mut errors);
    let typ = root
        .named_child(0)
        .map(|n| types(n, &doc.body, &TypeContext::default()));
    if let Some(Err(node_err)) = typ {
        for (node, msg) in node_err {
            errors.push((node, format!("Type Error: {}", msg)));
        }
    }
    errors
        .into_iter()
        .filter_map(|(node, msg)| {
            Some(Diagnostic {
                range: range_convert(node.range()).ok()?,
                severity: Some(lsp_types::DiagnosticSeverity::Error),
                message: msg,
                ..Default::default()
            })
        })
        .collect()
}

pub fn publish_diagnostics(
    uri: &Uri,
    diagnostics: Vec<Diagnostic>,
    sender: &Sender<Message>,
) -> color_eyre::Result<()> {
    sender.send(Message::Notification(lsp_server::Notification::new(
        PublishDiagnosticsNotification::METHOD.into(),
        PublishDiagnosticsParams {
            uri: uri.clone(),
            version: None,
            diagnostics: diagnostics,
        },
    )))?;
    Ok(())
}

use crate::{
    common::{state::Doc, util::range_convert},
    language::{parses::parses, type_context::TypeContext, type_system::types},
};
use crossbeam_channel::Sender;
use lsp_server::Message;
use lsp_types::{
    Diagnostic, Notification, PublishDiagnosticsNotification, PublishDiagnosticsParams, Uri,
};

/// also sets the type which the whole doc evaluates to
pub fn compute_diagnostics(doc: &mut Doc) -> Vec<Diagnostic> {
    let root = doc.tree.root_node();
    let mut errors = vec![];
    parses(root, &mut errors);
    doc.type_cache = match root
        .named_child(0)
        .map(|n| types(n, &doc.body, &TypeContext::default()))
    {
        Some(Err(node_err)) => {
            for (node, msg) in node_err {
                errors.push((node, format!("Type Error: {}", msg)));
            }
            None
        }
        Some(Ok(typ)) => Some(typ),
        None => None,
    };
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

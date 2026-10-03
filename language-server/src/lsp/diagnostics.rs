use crate::{
    common::{state::Doc, util::point_to_position}, language::{parses::parses, standard_library::TypeContext, type_system::types},
};
use anyhow::Result;
use crossbeam_channel::Sender;
use lsp_server::Message;
use lsp_types::{
    Diagnostic, Notification, PublishDiagnosticsNotification, PublishDiagnosticsParams, Range, Uri,
};

pub fn compute_diagnostics(doc: &mut Doc) -> Vec<Diagnostic> {
    let root = doc.tree.root_node();
    let mut errors = vec![];
    parses(root, &mut errors);
    let typ = root
        .named_child(0)
        .map(|n| types(n, &doc.body, &TypeContext::default()));
    if let Some(Err(node_err)) = typ {
        for (node, msg) in node_err.into_iter() {
            errors.push((node, format!("Type Error: {}", msg)));
        }
    }
    errors
        .into_iter()
        .map(|err| Diagnostic {
            range: Range::new(
                point_to_position(err.0.start_position()).unwrap(),
                point_to_position(err.0.end_position()).unwrap(),
            ),
            severity: Some(lsp_types::DiagnosticSeverity::Error),
            code: None,
            code_description: None,
            source: None,
            message: err.1,
            tags: None,
            related_information: None,
            data: None,
        })
        .collect()
}

pub fn publish_diagnostics(
    uri: &Uri,
    diagnostics: Vec<Diagnostic>,
    sender: &Sender<Message>,
) -> Result<()> {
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

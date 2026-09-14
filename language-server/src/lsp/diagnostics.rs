use crate::{
    language::type_system::types,
    shared::{state::Doc, util::point_to_position},
};
use anyhow::Result;
use crossbeam_channel::Sender;
use lsp_server::Message;
use lsp_types::{
    Diagnostic, Notification, PublishDiagnosticsNotification, PublishDiagnosticsParams, Range, Uri,
};
use tree_sitter::Node;

pub fn parses<'a>(root: Node<'a>, errors: &mut Vec<(Node<'a>, String)>) -> bool { // TODO: should be in language.rs?
    if root.is_error() || root.is_missing() {
        errors.push((root, root.to_string()));
        return false;
    }
    let mut p = true;
    let cursor = &mut root.walk();
    for child in root.children(cursor) {
        p = parses(child, errors) && p;
    }
    return p;
}

pub fn compute_diagnostics(doc: &mut Doc) {
    let root = doc.tree.root_node();
    let mut errors = vec![];
    parses(root, &mut errors);
    let _typ = root
        .named_child(0)
        .map(|n| types(n, &mut errors, &doc.body));
    doc.diagnostics = errors
        .iter()
        .map(|err| Diagnostic {
            range: Range::new(
                point_to_position(err.0.start_position()).unwrap(),
                point_to_position(err.0.end_position()).unwrap(),
            ),
            severity: Some(lsp_types::DiagnosticSeverity::Error),
            code: None,
            code_description: None,
            source: None,
            message: err.1.clone(),
            tags: None,
            related_information: None,
            data: None,
        })
        .collect();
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

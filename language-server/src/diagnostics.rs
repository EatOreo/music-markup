use crate::{
    state::Doc,
    util::{log_info, point_to_position},
};
use anyhow::Result;
use lsp_server::{Connection, Message};
use lsp_types::{
    Diagnostic, Notification, PublishDiagnosticsNotification, PublishDiagnosticsParams, Range, Uri,
};
use tree_sitter::Node;

pub fn parses<'a>(root: Node<'a>, errors: &mut Vec<(Node<'a>, String)>) -> bool {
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

pub fn publish_diagnostics(uri: &Uri, doc: &Doc, conn: &Connection) -> Result<()> {
    let root = doc.tree.root_node();
    let _ = log_info(conn, String::from("\n"));
    let _ = log_info(conn, root.to_string());
    let mut errors = vec![];
    parses(root, &mut errors);
    let diagnostics = errors.iter().map(|err| Diagnostic {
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
    });
    conn.sender
        .send(Message::Notification(lsp_server::Notification::new(
            PublishDiagnosticsNotification::METHOD.into(),
            PublishDiagnosticsParams {
                uri: uri.clone(),
                version: None,
                diagnostics: diagnostics.collect(),
            },
        )))?;
    Ok(())
}

use crossbeam_channel::Sender;
use lsp_types::{Diagnostic, Range, Uri};
use tree_sitter::Node;

use crate::{lsp::lsp::NotifyLSP, common::util::range_of_node};

pub fn play_diagnostics(uri: &Uri, ranges: Vec<Range>, lsp_sender: &Sender<NotifyLSP>) {
    let dias = ranges.iter().map(|range| Diagnostic {
        range: *range,
        severity: Some(lsp_types::DiagnosticSeverity::Information),
        code: None,
        code_description: None,
        source: None,
        message: "swag".to_owned(),
        tags: None,
        related_information: None,
        data: None,
    });
    let _ = lsp_sender.send(NotifyLSP::Diagnostics(uri.clone(), dias.collect()));
}

pub fn error_diagnostics<'a>(
    uri: &Uri,
    errors: &Vec<(Node<'a>, String)>,
    lsp_sender: &Sender<NotifyLSP>,
) {
    let dias = errors.iter().filter_map(|err| Some(Diagnostic {
        range: range_of_node(err.0).ok()?,
        severity: Some(lsp_types::DiagnosticSeverity::Error),
        code: None,
        code_description: None,
        source: None,
        message: err.1.clone(),
        tags: None,
        related_information: None,
        data: None,
    }));
    let _ = lsp_sender.send(NotifyLSP::Diagnostics(uri.clone(), dias.collect()));
}

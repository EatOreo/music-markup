use crate::{Module, NotifyTUI, common::util::range_convert, lsp::lsp::NotifyLSP};
use crossbeam_channel::Sender;
use lsp_types::{Diagnostic, Uri};
use tree_sitter::Range;

pub struct SeDiagnostics {
    pub highlights: Vec<(u32, Range)>,
    pub errors: Vec<(Range, String)>,
    pub warnings: Vec<(Range, String)>,
}

impl SeDiagnostics {
    pub fn new() -> Self {
        SeDiagnostics {
            highlights: vec![],
            errors: vec![],
            warnings: vec![],
        }
    }
    pub fn send(&self, uri: Uri, lsp_sender: &Sender<NotifyLSP>) {
        let highlight_dias = self.highlights.iter().filter_map(|(_, range)| {
            Some(Diagnostic {
                range: range_convert(*range).ok()?,
                severity: Some(lsp_types::DiagnosticSeverity::Information),
                message: "swag".to_owned(),
                ..Default::default()
            })
        });
        let err_dias = self.errors.iter().filter_map(|(range, msg)| {
            Some(Diagnostic {
                range: range_convert(*range).ok()?,
                severity: Some(lsp_types::DiagnosticSeverity::Error),
                message: format!("Playtime Error: {}", msg),
                ..Default::default()
            })
        });
        let warning_dias = self.warnings.iter().filter_map(|(range, msg)| {
            Some(Diagnostic {
                range: range_convert(*range).ok()?,
                severity: Some(lsp_types::DiagnosticSeverity::Warning),
                message: format!("Playtime Warning: {}", msg),
                ..Default::default()
            })
        });
        let _ = lsp_sender.send(NotifyLSP::Diagnostics(
            uri.clone(),
            highlight_dias.chain(err_dias).chain(warning_dias).collect(),
        ));
    }

    pub fn rm_expired_highlights(&mut self, g_beat: u32) {
        self.highlights
            .sort_unstable_by_key(|(last_beat, _)| *last_beat);
        self.highlights.reverse();
        while self.highlights.pop_if(|(lb, _)| *lb < g_beat).is_some() {}
    }

    pub fn log_errors_and_warnings(&self, tui_sender: &Sender<NotifyTUI>) {
        for (rang, msg) in &self.errors {
            let _ = tui_sender.send(NotifyTUI::Log(
                Module::SE,
                format!(
                    "[{},{}] Error: {}",
                    rang.start_point.row, rang.start_point.column, msg
                ),
            ));
        }
        for (rang, msg) in &self.warnings {
            let _ = tui_sender.send(NotifyTUI::Log(
                Module::SE,
                format!(
                    "[{},{}] Warning: {}",
                    rang.start_point.row, rang.start_point.column, msg
                ),
            ));
        }
    }
}

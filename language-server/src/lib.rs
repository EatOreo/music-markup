use lsp_types::Uri;
pub mod common;
pub mod language;
pub mod lsp;
pub mod sound_engine;

pub enum NotifyTUI {
    Log(Module, String),
    OpenedDoc(Uri),
    ClosedDoc(Uri),
    StoppedPlaying,
}
#[derive(Debug)]
pub enum Module {
    TUI,
    SE,
    LSP,
}


pub mod common;
pub mod language;
pub mod lsp;
pub mod sound_engine;

pub enum NotifyTUI {
    Log(Module, String),
}
#[derive(Debug)]
pub enum Module {
    TUI,
    SE,
    LSP,
}


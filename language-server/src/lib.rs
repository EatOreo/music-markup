use lsp_types::Uri;
use clap::Parser;
pub mod common;
pub mod language;
pub mod lsp;
pub mod sound_engine;
pub mod tui;

#[derive(Parser, Debug)]
#[command(version = "0.1.0", about = "muke music markup language")]
pub struct Settings {
    #[arg(long, default_value_t = 158, value_parser = clap::value_parser!(u64).range(20..=400))]
    pub bpm: u64,
}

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
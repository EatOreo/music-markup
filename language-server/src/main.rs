mod diagnostics;
mod handle_notification;
mod lsp;
mod state;
mod util;

use crate::lsp::spawn_language_server;
use crate::state::{Doc, ServerState};
use crossterm::event::{KeyCode, KeyModifiers};
use lsp_types::Uri;
use ratatui::widgets::Block;
use ratatui::{DefaultTerminal, Frame};
use std::time::Duration;

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    ratatui::run(app)?;
    Ok(())
}

fn app(terminal: &mut DefaultTerminal) -> std::io::Result<()> {
    let (_lsp_thread_handler, state) = spawn_language_server().unwrap();

    let _ = terminal.clear();
    loop {
        {
            let state = state.read().unwrap();
            terminal.draw(|frame| render(frame, &state))?;
        }
        if crossterm::event::poll(Duration::from_millis(100))?
            && let Some(key) = crossterm::event::read()?.as_key_press_event()
        {
            match key.code {
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    std::process::exit(1)
                }
                KeyCode::Char('q') | KeyCode::Esc => std::process::exit(1),
                _ => {}
            }
        }
    }
}

fn render(frame: &mut Frame, state: &ServerState) {
    let t = match state.docs.iter().collect::<Vec<(&Uri, &Doc)>>().get(0) {
        Some((_, doc)) => {
            doc.tree.root_node().to_sexp()
        },
        None => "no mukes".to_owned(),
    };

    let block = Block::bordered().title("muke");
    frame.render_widget(t, block.inner(frame.area()));
    frame.render_widget(block, frame.area());
}

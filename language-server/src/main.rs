mod diagnostics;
mod handle_notification;
mod handle_request;
mod lsp;
mod sound_engine;
mod state;
mod util;
mod language; 
mod type_system;

use crate::lsp::spawn_language_server;
use crate::sound_engine::spawn_sound_engine;
use crate::state::{Doc, ServerState};
use crossterm::event::KeyCode;
use lsp_types::Uri;
use ratatui::widgets::Block;
use ratatui::{DefaultTerminal, Frame};
use std::sync::Arc;
use std::time::Duration;


fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    ratatui::run(app)?;
    Ok(())
}

fn app(terminal: &mut DefaultTerminal) -> std::io::Result<()> {
    let (_lsp_thread_handler, state, lsp_sender) = spawn_language_server().unwrap();
    let (_sound_engine_thread_handler, se_sender) = spawn_sound_engine(Arc::clone(&state), lsp_sender);
    
    let mut playing = false;

    let _ = terminal.clear();
    loop {
        {
            let state = state.read().unwrap();
            terminal.draw(|frame| render(frame, &state, playing))?;
        }

        if crossterm::event::poll(Duration::from_millis(100))?
            && let Some(key) = crossterm::event::read()?.as_key_press_event()
        {
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => {
                    se_sender
                        .send(sound_engine::NotifyEngine::Shutdown)
                        .unwrap();
                    let _ = terminal.clear();
                    std::process::exit(1);
                }
                KeyCode::Char(' ') => {
                    playing = !playing;
                    se_sender
                    .send(if playing {sound_engine::NotifyEngine::Start} else {sound_engine::NotifyEngine::Stop})
                    .unwrap()
                },
                _ => (),
            }
        }
    }
}

fn render(frame: &mut Frame, state: &ServerState, playing: bool) {
    let t = match state.docs.iter().collect::<Vec<(&Uri, &Doc)>>().get(0) {
        Some((_, doc)) => doc.tree.root_node().to_sexp(),
        None => "no mukes".to_owned(),
    };

    let block = Block::bordered().title(if playing {"playing"} else {"paused"});
    frame.render_widget(t, block.inner(frame.area()));
    frame.render_widget(block, frame.area());
}

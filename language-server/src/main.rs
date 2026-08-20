mod diagnostics;
mod handle_notification;
mod state;
mod util;
mod lsp;

use crate::lsp::{ClientConnection, start_language_server};
use crate::state::{Doc, ServerState};
use core::panic;
use crossterm::event::{KeyCode, KeyModifiers};
use lsp_server::Connection;
use lsp_types::Uri;
use ratatui::widgets::List;
use ratatui::{DefaultTerminal, Frame};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use std::{collections::HashMap, thread};
use tree_sitter::Parser;


fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    ratatui::run(app)?;
    Ok(())
}

fn app(terminal: &mut DefaultTerminal) -> std::io::Result<()> {
    let docs: HashMap<Uri, Doc> = HashMap::default();
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_muke::LANGUAGE.into())
        .expect("Error loading tree sitter muke grammar");
    let state = Arc::new(Mutex::new(ServerState { docs, parser }));

    let (tx, rx) = mpsc::channel::<ClientConnection>();
    let lsp_state = Arc::clone(&state);
    let _lsp_thread_handler = thread::spawn(|| { // TODO: move spawning thread into start_language_server function?
        let (lsp_connection, io_thread) = Connection::listen("localhost:8053").unwrap();
        let _err = start_language_server(lsp_connection, lsp_state, tx);
        io_thread.join().unwrap();
    });

    let mut connected = false;
    loop {
        {
            let state = state.lock().unwrap();
            terminal.draw(|frame| render(frame, &connected, &state))?;
        }
        if crossterm::event::poll(Duration::from_millis(100))?
            && let Some(key) = crossterm::event::read()?.as_key_press_event()
        {
            match key.code {
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    panic!("quitted")
                }
                KeyCode::Char('q') | KeyCode::Esc => panic!("quitted"),
                _ => {}
            }
        }
        // TODO: cross beam ting to listen to both channels?
        if let Ok(c) = rx.try_recv() {
            connected = match c {
                ClientConnection::Connected => true,
                ClientConnection::Disconnected => false,
            }
        }
    }
    // _lsp_thread_handler.join().unwrap();
}

fn render(frame: &mut Frame, connected: &bool, state: &ServerState) {
    if *connected {
        frame.render_widget("connected to client with LSP", frame.area());
        let docs: Vec<String> = state.docs.keys().map(|k| k.to_string()).collect();
        frame.render_widget(List::new(docs), frame.area());
    } else {
        frame.render_widget("not connected", frame.area());
    }
}

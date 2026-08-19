mod diagnostics;
mod handle_notification;
mod state;
mod util;

use crate::state::Doc;
use crate::util::log_info;
use crate::{handle_notification::handle_notification, state::ServerState};
use core::panic;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use crossterm::event::{KeyCode, KeyEventKind, KeyModifiers};
use lsp_server::{Connection, Message};
use lsp_types::{InitializeParams, ServerCapabilities, TextDocumentSync, Uri};
use ratatui::widgets::List;
use ratatui::{
    DefaultTerminal, Frame,
};
use std::{
    collections::HashMap,
    error::Error,
    thread,
};
use tree_sitter::Parser;

enum ClientConnection {
    Connected,
    Disconnected
}

// TODO: seperate UI and LSP in two files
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
    let _lsp_thread_handler = thread::spawn(|| {
        let (connection, io_thread) = Connection::listen("localhost:8053").unwrap();
        let _err = start_language_server(connection, lsp_state, tx);
        io_thread.join().unwrap();
    });

    let mut connected = false;
    loop {
        {
            let state = state.lock().unwrap();
            terminal.draw(|frame| render(frame, &connected, &state))?;
        }
        if crossterm::event::poll(Duration::from_millis(100))? && let Some(key) = crossterm::event::read()?.as_key_press_event() {
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => {
                    panic!("quitted")},
                _ => {}
            }
            if key.kind == KeyEventKind::Press
                && key.code == KeyCode::Char('c')
                && key.modifiers.contains(KeyModifiers::CONTROL)
            {
                panic!("quitted")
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
    }
    else {
        frame.render_widget("not connected", frame.area());
    }
}

fn start_language_server(
    connection: Connection,
    state: Arc<Mutex<ServerState>>,
    tx: Sender<ClientConnection>
) -> std::result::Result<(), Box<dyn Error + Sync + Send>> {
    let caps = ServerCapabilities {
        // OBS this is send directly as initialize response and not wrapped in json object as in the example
        text_document_sync: Some(TextDocumentSync::Kind(
            lsp_types::TextDocumentSyncKind::Full,
        )),
        // hover_provider: Some(lsp_types::HoverProvider::Bool(true)),
        // inlay_hint_provider: Some(lsp_types::InlayHintProvider::Bool(true)),
        // definition_provider: Some(lsp_types::DefinitionProvider::Bool(true)),
        ..Default::default()
    };
    let init_params = connection.initialize(serde_json::json!(caps))?;
    log_info(&connection, "muke Language Server started".to_string())?;
    let _init: InitializeParams = serde_json::from_value(init_params)?;

    tx.send(ClientConnection::Connected)?;
    for msg in &connection.receiver { // TODO: this is crossbeam_channel unbounded stuff!
        let mut state = state.lock().unwrap();
        match msg {
            Message::Notification(note) => handle_notification(&connection, &note, &mut state)?,
            Message::Request(req) => {
                if connection.handle_shutdown(&req)? {
                    tx.send(ClientConnection::Disconnected)?;
                    break;
                }
                // let response = handle_request(&connection, &req, &mut state)?;
                // connection.sender.send(response)?
            }
            Message::Response(_) => (),
        }
    }
    Ok(())
}

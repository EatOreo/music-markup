use crate::util::log_info;
use crate::{handle_notification::handle_notification, state::ServerState};
use lsp_server::{Connection, Message};
use lsp_types::{InitializeParams, ServerCapabilities, TextDocumentSync};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::error::Error;

pub enum ClientConnection {
    Connected,
    Disconnected,
}

pub fn start_language_server(
    lsp_connection: Connection,
    state: Arc<Mutex<ServerState>>,
    tx: Sender<ClientConnection>,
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
    let init_params = lsp_connection.initialize(serde_json::json!(caps))?;
    log_info(&lsp_connection, "muke Language Server started".to_string())?;
    let _init: InitializeParams = serde_json::from_value(init_params)?;

    tx.send(ClientConnection::Connected)?;
    for msg in &lsp_connection.receiver {
        // TODO: this is crossbeam_channel unbounded stuff!
        let mut state = state.lock().unwrap();
        match msg {
            Message::Notification(note) => handle_notification(&lsp_connection, &note, &mut state)?,
            Message::Request(req) => {
                if lsp_connection.handle_shutdown(&req)? {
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

pub mod handle_request;
pub mod diagnostics;
pub mod handle_notification;
use crate::shared::state::{Doc, SyncState};
use crate::shared::util::log_info;
use crate::{lsp::handle_notification::handle_notification, lsp::handle_request::handle_request, shared::state::ServerState};
use anyhow::Result;
use crossbeam_channel::Sender;
use lsp_server::{Connection, Message};
use lsp_types::{InitializeParams, ServerCapabilities, TextDocumentSync, Uri};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::thread::{self, JoinHandle};
use tree_sitter::Parser;

pub fn spawn_language_server() -> Result<(JoinHandle<()>, SyncState, Sender<Message>)> {
    let docs: HashMap<Uri, Doc> = HashMap::default();
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_muke::LANGUAGE.into())
        .expect("Error loading tree sitter muke grammar");
    let state = Arc::new(RwLock::new(ServerState { docs, parser }));

    let (lsp_connection, io_thread) = Connection::connect("localhost:8053")?;
    let sender_clone = Sender::clone(&lsp_connection.sender);

    let caps = ServerCapabilities {
        text_document_sync: Some(TextDocumentSync::Kind(
            lsp_types::TextDocumentSyncKind::Full,
        )),
        hover_provider: Some(lsp_types::HoverProvider::Bool(true)),
        // inlay_hint_provider: Some(lsp_types::InlayHintProvider::Bool(true)),
        ..Default::default()
    };
    let init_params = lsp_connection.initialize(serde_json::json!(caps))?;

    log_info(&lsp_connection.sender, "muke Language Server initialized".to_string())?;
    let _init: InitializeParams = serde_json::from_value(init_params)?;

    let lsp_state = Arc::clone(&state);
    let lsp_main_loop_handler = thread::spawn(move || {
        for msg in &lsp_connection.receiver {
            let mut state = lsp_state.write().unwrap();
            match msg {
                Message::Notification(note) => {
                    handle_notification(&lsp_connection, &note, &mut state).unwrap()
                }
                Message::Request(req) => {
                    if lsp_connection.handle_shutdown(&req).unwrap() {
                        break;
                    }
                    let response = handle_request(&req, &mut state).unwrap();
                    lsp_connection.sender.send(response).unwrap()
                }
                Message::Response(_) => (),
            }
        }
        io_thread.join().unwrap();
    });
    Ok((lsp_main_loop_handler, state, sender_clone))
}

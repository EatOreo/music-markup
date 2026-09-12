pub mod diagnostics;
pub mod handle_notification;
pub mod handle_request;
use crate::lsp::diagnostics::publish_diagnostics;
use crate::shared::state::{Doc, SyncState};
use crate::shared::util::log_info;
use crate::{
    lsp::handle_notification::handle_notification, lsp::handle_request::handle_request,
    shared::state::ServerState,
};
use anyhow::Result;
use core::panic;
use crossbeam_channel::{Sender, select};
use lsp_server::{Connection, Message};
use lsp_types::{Diagnostic, InitializeParams, ServerCapabilities, TextDocumentSync, Uri};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::thread::{self, JoinHandle};
use tree_sitter::Parser;

pub enum NotifyLSP {
    Diagnostics(Uri, Vec<Diagnostic>),
}

pub fn spawn_language_server() -> Result<(JoinHandle<()>, SyncState, Sender<NotifyLSP>)> {
    let (s, r) = crossbeam_channel::unbounded();
    let docs: HashMap<Uri, Doc> = HashMap::default();
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_muke::LANGUAGE.into())
        .expect("Error loading tree sitter muke grammar");
    let state = Arc::new(RwLock::new(ServerState { docs, parser }));

    let (lsp_connection, io_thread) = Connection::connect("localhost:8053")?;

    let caps = ServerCapabilities {
        text_document_sync: Some(TextDocumentSync::Kind(
            lsp_types::TextDocumentSyncKind::Full,
        )),
        hover_provider: Some(lsp_types::HoverProvider::Bool(true)),
        ..Default::default()
    };
    let init_params = lsp_connection.initialize(serde_json::json!(caps))?;

    log_info(
        &lsp_connection.sender,
        "muke Language Server initialized".to_string(),
    )?;
    let _init: InitializeParams = serde_json::from_value(init_params)?;

    let lsp_state = Arc::clone(&state);
    let lsp_main_loop_handler = thread::spawn(move || {
        loop {
            select! {
                recv(lsp_connection.receiver) -> msg => {
                    let mut state = lsp_state.write().unwrap();
                    match msg {
                        Ok(Message::Notification(note)) => {
                            handle_notification(&lsp_connection, &note, &mut state).unwrap()
                        }
                        Ok(Message::Request(req)) => {
                            if lsp_connection.handle_shutdown(&req).unwrap() {
                                break
                            }
                            let response = handle_request(&req, &mut state).unwrap();
                            lsp_connection.sender.send(response).unwrap()
                        }
                        Ok(Message::Response(_)) => (),
                        Err(err) => panic!("{}", err),
                    }
                }
                recv(r) -> note => match note {
                    Ok(NotifyLSP::Diagnostics(uri, mut dias)) => {
                        let state = lsp_state.read().unwrap();
                        if let Some(doc) = state.docs.get(&uri) {
                            dias.append(&mut doc.diagnostics.clone());
                            let _ = publish_diagnostics(&uri, dias, &lsp_connection.sender);
                        }
                    },
                    Err(err) => panic!("{}", err),
                }
            }
        }
        io_thread.join().unwrap();
    });
    Ok((lsp_main_loop_handler, state, s))
}

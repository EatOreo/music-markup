use crate::{Module, NotifyTUI};
use crate::lsp::diagnostics::publish_diagnostics;
use crate::common::state::{Doc, SyncState};
use crate::{
    lsp::handle_notification::handle_notification, lsp::handle_request::handle_request,
    common::state::ServerState,
};
use anyhow::Result;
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

pub fn spawn_lsp(lsp_connection: Connection, tui_sender: Sender<NotifyTUI>) -> Result<(JoinHandle<()>, SyncState, Sender<NotifyLSP>)> {
    let (s, r) = crossbeam_channel::unbounded();
    let docs: HashMap<Uri, Doc> = HashMap::default();
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_muke::LANGUAGE.into())
        .expect("Error loading tree sitter muke grammar");
    let state = Arc::new(RwLock::new(ServerState { docs, parser, active_doc_uri: None }));
    let lsp_state = Arc::clone(&state);
    let mut dias: HashMap<Uri, Vec<Diagnostic>> = HashMap::default();

    let caps = ServerCapabilities {
        text_document_sync: Some(TextDocumentSync::Kind(
            lsp_types::TextDocumentSyncKind::Full,
        )),
        hover_provider: Some(lsp_types::HoverProvider::Bool(true)),
        ..Default::default()
    };

    let lsp_main_loop_handler = thread::spawn(move || {
        let _ = tui_sender.send(NotifyTUI::Log(Module::LSP, "lsp spawned".to_owned()));
        let init_params = lsp_connection.initialize(serde_json::json!(caps)).unwrap();
        let _init: InitializeParams = serde_json::from_value(init_params).unwrap();
        loop {
            select! {
                recv(lsp_connection.receiver) -> msg => {
                    let mut state = lsp_state.write().unwrap();
                    match msg.unwrap() {
                        Message::Notification(note) => {
                            handle_notification(&lsp_connection, &note, &mut state, &tui_sender, &mut dias).unwrap()
                        }
                        Message::Request(req) => {
                            if lsp_connection.handle_shutdown(&req).unwrap() {
                                break
                            }
                            let response = handle_request(&req, &mut state).unwrap();
                            lsp_connection.sender.send(response).unwrap()
                        }
                        Message::Response(_) => (),
                    }
                }
                recv(r) -> msg => match msg.unwrap() {
                    NotifyLSP::Diagnostics(uri, mut msg_dias) => {
                        if let Some(doc_dias) = dias.get(&uri) {
                            msg_dias.append(&mut doc_dias.clone());
                            let _ = publish_diagnostics(&uri, msg_dias, &lsp_connection.sender);
                        }
                    },
                }
            }
        }
    });
    Ok((lsp_main_loop_handler, state, s))
}

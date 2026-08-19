mod state;
mod util;
mod handle_notification;
mod diagnostics;

use crate::state::Doc;
use crate::util::log_info;
use crate::{
    handle_notification::handle_notification, state::ServerState,
};
use lsp_server::{Connection, Message};
use lsp_types::{InitializeParams, ServerCapabilities, TextDocumentSync, Uri};
use std::{collections::HashMap, error::Error};
use tree_sitter::Parser;

fn main() -> std::result::Result<(), Box<dyn Error + Sync + Send>> {
    let (connection, io_thread) = Connection::listen("localhost:8053")?;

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
    main_loop(connection, init_params)?;
    io_thread.join()?;
    Ok(())
}

fn main_loop(
    connection: Connection,
    params: serde_json::Value,
) -> std::result::Result<(), Box<dyn Error + Sync + Send>> {
    let _init: InitializeParams = serde_json::from_value(params)?;
    let docs: HashMap<Uri, Doc> = HashMap::default();
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_muke::LANGUAGE.into())
        .expect("Error loading tree sitter muke grammar");
    let mut state = ServerState { docs, parser };

    for msg in &connection.receiver {
        match msg {
            Message::Notification(note) => handle_notification(&connection, &note, &mut state)?,
            Message::Request(req) => {
                if connection.handle_shutdown(&req)? {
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

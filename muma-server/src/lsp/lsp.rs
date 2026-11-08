use crate::common::file_manager::FileManager;
use crate::common::state::{Doc, SyncState};
use crate::lsp::commands::Commands;
use crate::lsp::diagnostics::publish_diagnostics;
use crate::lsp::muma_parser::MumaParser;
use crate::lsp::semantic_tokens::TokenType;
use crate::{Module, NotifyTUI};
use crate::{
    common::state::ServerState, lsp::handle_notification::handle_notification,
    lsp::handle_request::handle_request,
};
use color_eyre::eyre::eyre;
use crossbeam_channel::{Receiver, Sender, select};
use lsp_server::{Connection, Message};
use lsp_types::{ClientCapabilities, Diagnostic, InitializeParams, ServerCapabilities, ShowDocumentParams, ShowDocumentRequest, TextDocumentSync, Uri, WorkDoneProgressOptions};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::thread::{self, JoinHandle};
use strum::IntoEnumIterator;

pub enum NotifyLSP {
    Diagnostics(Uri, Vec<Diagnostic>),
    OpenDocument(Uri),
}

pub fn spawn_lsp(
    lsp_connection: Connection,
    lsp_receiver: Receiver<NotifyLSP>,
    tui_sender: Sender<NotifyTUI>,
    file_manager: FileManager,
) -> (JoinHandle<()>, SyncState) {
    let docs: HashMap<Uri, Doc> = HashMap::new();
    let mut muma_parser = MumaParser::default();
    let sync_state = Arc::new(RwLock::new(ServerState {
        docs,
        active_doc_uri: None,
    }));
    let lsp_sync_state = Arc::clone(&sync_state);
    let mut diagnostics: HashMap<Uri, Vec<Diagnostic>> = HashMap::new();

    let caps = ServerCapabilities {
        text_document_sync: Some(TextDocumentSync::Kind(
            lsp_types::TextDocumentSyncKind::Full,
        )),
        hover_provider: Some(lsp_types::HoverProvider::Bool(true)),
        semantic_tokens_provider: Some(lsp_types::SemanticTokensProvider::SemanticTokensOptions(
            lsp_types::SemanticTokensOptions {
                legend: lsp_types::SemanticTokensLegend {
                    token_types: TokenType::iter().map(TokenType::into).collect(),
                    token_modifiers: vec![],
                },
                range: None,
                full: Some(lsp_types::Full::Bool(true)),
                work_done_progress_options: WorkDoneProgressOptions::new(None),
            },
        )),
        completion_provider: Some(lsp_types::CompletionOptions {
            trigger_characters: Some([".", "@", "/"].map(|s| s.to_owned()).to_vec()),
            all_commit_characters: None,
            resolve_provider: None,
            completion_item: None,
            work_done_progress_options: WorkDoneProgressOptions::new(None),
        }),
        execute_command_provider: Some(lsp_types::ExecuteCommandOptions {
            commands: Commands::iter().map(Commands::into).collect(),
            work_done_progress_options: WorkDoneProgressOptions::new(None),
        }),
        code_lens_provider: Some(lsp_types::CodeLensOptions {
            resolve_provider: Some(true),
            work_done_progress_options: WorkDoneProgressOptions::new(None),
        }),
        ..Default::default()
    };

    let lsp_main_loop_handler = thread::spawn(move || {
        let _ = tui_sender.send(NotifyTUI::Log(Module::LSP, "lsp spawned".to_owned()));
        let init_params_json = match lsp_connection.initialize(serde_json::json!(caps)) {
            Ok(init_params) => init_params,
            Err(err) => {
                let _ = tui_sender.send(NotifyTUI::Log(
                    Module::LSP,
                    format!("ERROR initializing lsp: {}", err),
                ));
                return;
            }
        };
        let init_params: InitializeParams = match serde_json::from_value(init_params_json) {
            Ok(init_params) => init_params,
             Err(err) => {
                let _ = tui_sender.send(NotifyTUI::Log(
                    Module::LSP,
                    format!("ERROR deserializing init params: {}", err),
                ));
                return;
            }
        };
        
        let mut req_id_at = 0;
        let mut next_req_id = || {
            req_id_at += 1;
            lsp_server::RequestId::from(req_id_at)
        };
        loop {
            match lsp_loop(
                &lsp_receiver,
                &lsp_connection,
                &init_params.capabilities,
                &mut muma_parser,
                &lsp_sync_state,
                &file_manager,
                &tui_sender,
                &mut diagnostics,
                &mut next_req_id
            ) {
                Ok(false) => continue,
                Ok(true) => {
                    let _ = tui_sender.send(NotifyTUI::Log(
                        Module::LSP,
                        format!(
                            "lsp received shutdown request from client and shut down succesfully"
                        ),
                    ));
                    break;
                }
                Err(err) => {
                    let _ = tui_sender
                        .send(NotifyTUI::Log(Module::LSP, format!("LSP CRASHED! {}", err)));
                    break;
                }
            }
        }
    });
    (lsp_main_loop_handler, sync_state)
}

fn lsp_loop(
    msg_receiver: &Receiver<NotifyLSP>,
    lsp_connection: &Connection,
    client_capabilities: &ClientCapabilities,
    muma_parser: &mut MumaParser,
    sync_state: &SyncState,
    file_manager: &FileManager,
    tui_sender: &Sender<NotifyTUI>,
    diagnostics: &mut HashMap<Uri, Vec<Diagnostic>>,
    next_req_id: &mut impl FnMut() -> lsp_server::RequestId,
) -> color_eyre::Result<bool> {
    select! {
        recv(msg_receiver) -> msg => match msg? {
            NotifyLSP::Diagnostics(uri, mut msg_dias) => {
                if let Some(doc_dias) = diagnostics.get(&uri) {
                    msg_dias.append(&mut doc_dias.clone());
                    let _ = publish_diagnostics(&uri, msg_dias, &lsp_connection.sender);
                }
            },
            NotifyLSP::OpenDocument(uri) => {
                if client_capabilities.window.and_then(|c| c.show_document).map(|s| s.support).unwrap_or(false) {
                    let req_id = next_req_id();
                    let _ = lsp_connection.sender.send(
                        Message::Request(
                            lsp_server::Request::new(
                                req_id.clone(),
                                <ShowDocumentRequest as lsp_types::Request>::METHOD.into(),
                                ShowDocumentParams::new(uri.clone(), None, Some(true), None),
                            )
                        )
                    );
                    let _ = tui_sender.send(NotifyTUI::Log(Module::LSP, format!("request id {}, requested showDocument {}", req_id, uri)));
                }
                else {
                    let _ = tui_sender.send(NotifyTUI::Log(Module::LSP, format!("cannot show doc! lsp client does not support showDocument request")));
                }
            },
        },
        recv(lsp_connection.receiver) -> msg => {
            match msg? {
                Message::Notification(note) => {
                    let mut state = sync_state.write().map_err(|e| eyre!("sync state lock is poisoned! tried to write: {}", e))?;
                    handle_notification(&lsp_connection, &note, muma_parser, &mut state, &tui_sender, diagnostics)?
                }
                Message::Request(req) => {
                    if lsp_connection.handle_shutdown(&req)? {
                        return Ok(true)
                    }
                    let state = sync_state.read().map_err(|e| eyre!("sync state lock is poisoned! tried to read: {}", e))?;
                    let response = handle_request(req, &state, &file_manager, muma_parser, &tui_sender)?;
                    lsp_connection.sender.send(Message::Response(response))?
                }
                Message::Response(res) => {
                    let _ = tui_sender.send(
                        NotifyTUI::Log(
                            Module::LSP, 
                            format!("request id {}, received response {:?}, error {:?}", res.id, res.result, res.error)
                        )
                    );
                },
            }
        }
    }
    Ok(false)
}

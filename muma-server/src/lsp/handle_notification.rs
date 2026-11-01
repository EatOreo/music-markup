use crate::{
    Module, NotifyTUI,
    common::state::{Doc, ServerState},
    lsp::{
        diagnostics::{compute_diagnostics, publish_diagnostics},
        muma_parser::MumaParser,
    },
};
use color_eyre::eyre::eyre;
use crossbeam_channel::Sender;
use lsp_server::Connection;
use lsp_types::{
    Diagnostic, DidChangeTextDocumentNotification, DidChangeTextDocumentParams,
    DidCloseTextDocumentNotification, DidCloseTextDocumentParams, DidOpenTextDocumentNotification,
    DidOpenTextDocumentParams, LspNotificationMethod, Notification, Uri,
};
use std::collections::HashMap;

pub fn handle_notification(
    conn: &Connection,
    note: &lsp_server::Notification,
    muma_parser: &mut MumaParser,
    state: &mut ServerState,
    tui_sender: &Sender<NotifyTUI>,
    dias: &mut HashMap<Uri, Vec<Diagnostic>>,
) -> color_eyre::Result<()> {
    let method: LspNotificationMethod = note.method.clone().into();
    match method {
        DidOpenTextDocumentNotification::METHOD => {
            let p: DidOpenTextDocumentParams = serde_json::from_value(note.params.clone())?;
            let uri = p.text_document.uri;
            let _ = tui_sender.send(NotifyTUI::Log(
                Module::LSP,
                format!("opening muma document {}", uri),
            ));
            let tree = muma_parser
                .parser
                .parse(p.text_document.text.clone(), None)
                .ok_or_else(|| {
                    eyre!(
                        "muma parser failed to parse! doc body:\n{}",
                        p.text_document.text
                    )
                })?;
            let mut doc = Doc {
                body: p.text_document.text,
                tree,
                type_cache: None,
            };
            let doc_dias = compute_diagnostics(&mut doc);
            publish_diagnostics(&uri, doc_dias.clone(), &conn.sender)?;
            dias.insert(uri.clone(), doc_dias);
            state.docs.insert(uri.clone(), doc);
            let _ = tui_sender.send(NotifyTUI::OpenedDoc(uri));
        }
        DidCloseTextDocumentNotification::METHOD => {
            let p: DidCloseTextDocumentParams = serde_json::from_value(note.params.clone())?;
            let uri = p.text_document.uri;
            let _ = tui_sender.send(NotifyTUI::Log(
                Module::LSP,
                format!("closing muma document {}", uri),
            ));
            let _ = state.docs.remove(&uri);
            let _ = tui_sender.send(NotifyTUI::ClosedDoc(uri));
        }
        DidChangeTextDocumentNotification::METHOD => {
            let p: DidChangeTextDocumentParams = serde_json::from_value(note.params.clone())?;
            let uri = p.text_document.text_document_identifier.uri;
            if let Some(change) = p.content_changes.into_iter().next() {
                let mut doc = match change {
                    lsp_types::TextDocumentContentChangeEvent::TextDocumentContentChangePartial(_partial) => {
                        // TODO: when optimizations needed
                        panic!("INCREMENTAL textDocumentSync not implemented!!!");
                        // let (old_body, old_tree) = state.docs.get_mut(&uri).unwrap();
                        // let line_index = LineIndex::new(&partial.text);
                        // old_tree.edit(&InputEdit {
                        //     start_byte: 17,
                        //     old_end_byte: 17,
                        //     new_end_byte: 30,
                        //     start_position: Point::new(partial.range.start.line.try_into().unwrap(), partial.range.start.character.try_into().unwrap()),
                        //     old_end_position: Point::new(0, 17),
                        //     new_end_position: Point::new(0, 30),
                        // });
                        // (partial.text, state.parser.parse(partial.text, Some(old_tree)).unwrap())
                    },
                    lsp_types::TextDocumentContentChangeEvent::TextDocumentContentChangeWholeDocument(whole) => {
                        Doc {
                            body: whole.text.clone(),
                            tree: muma_parser
                                .parser
                                .parse(whole.text, None)
                                .ok_or_else(|| eyre!("muma parser failed to parse! at TextDocumentContentChangeWholeDocument"))?,
                            type_cache: None 
                        }
                    },
                };
                let doc_dias = compute_diagnostics(&mut doc);
                publish_diagnostics(&uri, doc_dias.clone(), &conn.sender)?;
                dias.insert(uri.clone(), doc_dias);
                state.docs.insert(uri, doc);
            }
        }
        _ => {}
    }
    Ok(())
}

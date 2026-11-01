mod common;
use crate::common::{muma_parser, parse_tree};
use crossbeam_channel::select;
use lsp_server::Connection;
use lsp_types::{
    CodeLensParams, CompletionContext, CompletionParams, Diagnostic, DiagnosticSeverity,
    DidChangeTextDocumentNotification, DidChangeTextDocumentParams,
    DidOpenTextDocumentNotification, DidOpenTextDocumentParams, ExecuteCommandParams,
    ExitNotification, Hover, HoverParams, HoverRequest, InitializeParams, InitializeRequest,
    InitializedNotification, InitializedParams, LanguageKind, Notification, PartialResultParams,
    Position, PublishDiagnosticsNotification, PublishDiagnosticsParams, Range, Request,
    ShutdownRequest, TextDocumentContentChangeEvent, TextDocumentContentChangeWholeDocument,
    TextDocumentIdentifier, TextDocumentItem, TextDocumentPositionParams, Uri,
    VersionedTextDocumentIdentifier, WorkDoneProgressParams,
};
use muma_server::{
    NotifyTUI,
    common::{
        file_manager::FileManagerCore,
        state::{Doc, ServerState},
    },
    lsp::{
        code_lens::compute_code_lens, commands::execute_command, completion::compute_completions,
        hover::compute_hover, lsp::spawn_lsp,
    },
};
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

#[test]
fn hover_all() {
    let doc_body = "
Inst {
  1 => triangle(262)
  2 => triangle(294)
  3 => triangle(330)
  4 => triangle(350).amplify(123)
  5 => triangle(392)
  6 => triangle(440)
  7 => triangle(464)
}
// tests
! Seq {
  [6 6 |55 4| 432|45 6|  6 |55 4| 432]
  [4   |1___|4___|5__ |3___|   2|    ]
  // [6___|    |2_1_|8 6_|6___|    |2_1_]
}";
    let tree = parse_tree(doc_body);
    let doc = Doc {
        body: doc_body.to_owned(),
        tree,
        type_cache: None
    };
    let text_document = TextDocumentIdentifier {
        uri: "file:///tmp/a.muma".parse::<Uri>().unwrap(),
    };

    let _compute_hover = |line, character| {
        compute_hover(
            &doc,
            HoverParams {
                work_done_progress_params: WorkDoneProgressParams::default(),
                text_document_position_params: TextDocumentPositionParams {
                    text_document: text_document.clone(),
                    position: Position { line, character },
                },
            },
        )
        .map(|h| h.contents)
    };
    assert!(format!("{:?}", _compute_hover(1, 0)).contains("Instrument<keys{1 2 3 4 5 6 7}>"));
    assert!(format!("{:?}", _compute_hover(2, 12)).contains("fun triangle(freq: Float) -> Source"));
    assert!(format!("{:?}", _compute_hover(2, 18)).contains("Float"));
    assert!(
        format!("{:?}", _compute_hover(5, 25))
            .contains("ext amplify(self: Source, val: Float) -> Source")
    );
    assert!(format!("{:?}", _compute_hover(11, 0)).contains("Playable"));
    assert!(format!("{:?}", _compute_hover(11, 2)).contains("Sequence<7 bars of 4/4, keys{1 2 3 4 5 6}>"));
    assert!(format!("{:?}", _compute_hover(13, 2)).contains("Sequence<7 bars of 4/4, keys{1 2 3 4 5}>"));
}

#[test]
fn completions_all() {
    let doc_body = "
Inst {
  1 => triangle(262).
  2 => triangle(262).am
}
// tests
! ";
    let tree = parse_tree(doc_body);
    let doc = Doc {
        body: doc_body.to_owned(),
        tree,
        type_cache: None
    };
    let text_document = TextDocumentIdentifier {
        uri: "file:///tmp/a.muma".parse::<Uri>().unwrap(),
    };

    let _compute_completions = |line, character, trigger_character: Option<String>| {
        compute_completions(
            &doc,
            CompletionParams {
                work_done_progress_params: WorkDoneProgressParams::default(),
                partial_result_params: PartialResultParams::default(),
                text_document_position_params: TextDocumentPositionParams {
                    text_document: text_document.clone(),
                    position: Position { line, character },
                },
                context: trigger_character.map(|c| CompletionContext {
                    trigger_kind: lsp_types::CompletionTriggerKind::TriggerCharacter,
                    trigger_character: Some(c),
                }),
            },
        )
        .items
    };
    // extensions
    let exs = _compute_completions(2, 21, Some(".".to_string()));
    assert!(exs.iter().find(|c| c.label.contains("amplify(")).is_some());
    assert!(exs.iter().find(|c| c.label.contains("mix(")).is_some());
    assert!(exs.iter().find(|c| c.label.contains("reverb(")).is_some());
    assert!(exs.iter().find(|c| c.label.contains("skip")).is_some());
    assert!(
        _compute_completions(3, 23, None)
            .iter()
            .find(|c| c.label.contains("amplify("))
            .is_some()
    );
    // general
    let ges = _compute_completions(6, 2, None);
    assert!(ges.iter().find(|c| c.label.contains("sine(")).is_some());
    assert!(ges.iter().find(|c| c.label.contains("file(")).is_some());
    assert!(ges.iter().find(|c| c.label.contains("Inst {")).is_some());
    assert!(ges.iter().find(|c| c.label.contains("Seq {")).is_some());
}

/// all instrument expression have a "Play Instrument" code lens
#[test]
fn code_lens_all_instruments() {
    let doc_body = "
Inst {
  2 => triangle(294)
  3 => Inst { 1 => sine(100) }
  4 => triangle(350).amplify(123)
}
! Seq {
  Inst {},
  [4   |1___|4___|5__ |3___|   2|    ]
  // [6___|    |2_1_|8 6_|6___|    |2_1_]
}";
    let tree = parse_tree(doc_body);
    let doc = Doc {
        body: doc_body.to_owned(),
        tree,
        type_cache: None
    };
    let text_document = TextDocumentIdentifier {
        uri: "file:///tmp/a.muma".parse::<Uri>().unwrap(),
    };
    let instruments_query = &muma_parser().lock().unwrap().instruments_query;

    let mut lenses = compute_code_lens(
        &doc,
        CodeLensParams {
            text_document: text_document.clone(),
            work_done_progress_params: WorkDoneProgressParams::default(),
            partial_result_params: PartialResultParams::default(),
        },
        instruments_query,
    );
    assert_eq!(lenses.len(), 3);
    assert!(lenses.iter().all(|l| {
        l.command
            .as_ref()
            .is_some_and(|c| c.title == "Play Instrument")
    }));

    let mut docs = HashMap::new();
    docs.insert(text_document.uri.clone(), doc);
    let server_state = ServerState {
        docs,
        active_doc_uri: None,
    };
    let file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    let (tui_sender, tui_receiver) = crossbeam_channel::unbounded();

    lenses.sort_by_key(|l| l.range.start);
    let first = &lenses[0];
    assert_eq!(first.range.start.line, 1);
    assert_eq!(first.range.start.character, 0);
    assert_eq!(first.range.end.line, 5);
    assert_eq!(first.range.end.character, 1);
    let command = first.command.as_ref().unwrap();
    let res = execute_command(
        &server_state,
        ExecuteCommandParams::new(
            command.command.clone(),
            command.arguments.clone(),
            WorkDoneProgressParams::default(),
        ),
        &file_manager,
        &tui_sender,
    );
    assert!(res.is_ok());
    let notif = tui_receiver.recv_timeout(Duration::from_secs(5));
    match notif {
        Ok(NotifyTUI::PlayInstrument(inst)) => {
            // assumes that an instrument value is created even though the broken key '3' is not well typed
            assert!(
                (inst.play_key(&'2').nth(100) != inst.play_key(&'4').nth(100))
                    && (inst.play_key(&'1').nth(100) == inst.play_key(&'3').nth(100))
            )
        }
        _ => assert!(false),
    }
    let second = &lenses[1];
    assert_eq!(second.range.start.line, 3);
    assert_eq!(second.range.start.character, 7);
    assert_eq!(second.range.end.line, 3);
    assert_eq!(second.range.end.character, 30);
    let command = second.command.as_ref().unwrap();
    let res = execute_command(
        &server_state,
        ExecuteCommandParams::new(
            command.command.clone(),
            command.arguments.clone(),
            WorkDoneProgressParams::default(),
        ),
        &file_manager,
        &tui_sender,
    );
    assert!(res.is_ok());
    let notif = tui_receiver.recv_timeout(Duration::from_secs(5));
    match notif {
        Ok(NotifyTUI::PlayInstrument(inst)) => {
            assert!(
                inst.play_key(&'1').nth(100) != inst.play_key(&'a').nth(100)
            )
        }
        _ => assert!(false),
    }
    let third = &lenses[2];
    assert_eq!(third.range.start.line, 7);
    assert_eq!(third.range.start.character, 2);
    assert_eq!(third.range.end.line, 7);
    assert_eq!(third.range.end.character, 9);
}

#[test]
fn lsp_integration() {
    let (timer_s, timer_r) = crossbeam_channel::unbounded::<bool>();
    let timer_thread_handler = thread::spawn(move || {
        let (tui_sender, _tui_receiver) = crossbeam_channel::unbounded();
        let (lsp_sender, lsp_receiver) = crossbeam_channel::unbounded();
        let (server_conn, client_conn) = Connection::memory();
        let file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
        let (lsp_thread_handler, _state) =
            spawn_lsp(server_conn, lsp_receiver, tui_sender.clone(), file_manager);

        // initialize LSP
        client_conn
            .sender
            .send(lsp_server::Message::Request(lsp_server::Request::new(
                1.into(),
                InitializeRequest::METHOD.into(),
                InitializeParams::default(),
            )))
            .unwrap();
        let _ = client_conn
            .receiver
            .recv_timeout(Duration::from_secs(1))
            .unwrap();
        client_conn
            .sender
            .send(lsp_server::Message::Notification(
                lsp_server::Notification::new(
                    InitializedNotification::METHOD.into(),
                    InitializedParams::default(),
                ),
            ))
            .unwrap();

        // open document not well typed doc
        client_conn
            .sender
            .send(lsp_server::Message::Notification(
                lsp_server::Notification::new(
                    DidOpenTextDocumentNotification::METHOD.into(),
                    DidOpenTextDocumentParams::new(TextDocumentItem::new(
                        "file:///tmp/a.muma".parse::<Uri>().unwrap(),
                        LanguageKind::new("muma"),
                        1,
                        "[x|xx]".to_owned(),
                    )),
                ),
            ))
            .unwrap();
        // expect diagnostic that it is not well typed
        if let lsp_server::Message::Notification(dias) = client_conn
            .receiver
            .recv_timeout(Duration::from_secs(1))
            .unwrap()
        {
            assert_eq!(
                dias.method,
                PublishDiagnosticsNotification::METHOD.to_string(),
                "expect diagnostics to be published after open document"
            );
            let p: PublishDiagnosticsParams = serde_json::from_value(dias.params).unwrap();
            assert!(
                p.diagnostics
                    .iter()
                    .any(|d| matches!(d.severity, Some(DiagnosticSeverity::Error))
                        && d.range.start.character == 3
                        && d.range.start.line == 0
                        && d.range.end.character == 5
                        && d.range.end.line == 0),
                "expect a diagnostic since program should not be well typed: \n {:?}",
                p.diagnostics
            );
        } else {
            panic!("DIAGNOSTIC NOT RETURNED")
        }

        // send diagnostic from other module (for instance when sound engine highlights beats)
        let dia = Diagnostic {
            range: Range::new(Position::new(0, 1), Position::new(0, 2)),
            severity: Some(DiagnosticSeverity::Information),
            message: "highlight test".to_owned(),
            ..Default::default()
        };
        lsp_sender
            .send(muma_server::lsp::lsp::NotifyLSP::Diagnostics(
                "file:///tmp/a.muma".parse::<Uri>().unwrap(),
                vec![dia],
            ))
            .unwrap();
        // expect highlight diagnostic as well as keeping the type error diagnostic
        if let lsp_server::Message::Notification(dias) = client_conn
            .receiver
            .recv_timeout(Duration::from_secs(1))
            .unwrap()
        {
            assert_eq!(
                dias.method,
                PublishDiagnosticsNotification::METHOD.to_string(),
                "expect diagnostics to be published after NotifyLSP::Diagnostics send to lsp module"
            );
            let p: PublishDiagnosticsParams = serde_json::from_value(dias.params).unwrap();
            assert!(
                p.diagnostics
                    .iter()
                    .any(|d| matches!(d.severity, Some(DiagnosticSeverity::Error))
                        && d.range.start.character == 3
                        && d.range.start.line == 0
                        && d.range.end.character == 5
                        && d.range.end.line == 0),
                "expect error diagnostic remains, that program is not well typed: \n {:?}",
                p.diagnostics
            );
            assert!(
                p.diagnostics.iter().any(|d| matches!(
                    d.severity,
                    Some(DiagnosticSeverity::Information)
                ) && d.range.start.character == 1
                    && d.range.start.line == 0
                    && d.range.end.character == 2
                    && d.range.end.line == 0
                    && d.message == "highlight test"),
                "expect highlight diagnostic just send with NotifyLSP::Diagnostics \n {:?}",
                p.diagnostics
            );
        } else {
            panic!("DIAGNOSTIC NOT RETURNED")
        }

        // change document to well typed
        let edit = TextDocumentContentChangeEvent::TextDocumentContentChangeWholeDocument(
            TextDocumentContentChangeWholeDocument::new("[x_|xx]".to_owned()),
        );
        client_conn
            .sender
            .send(lsp_server::Message::Notification(
                lsp_server::Notification::new(
                    DidChangeTextDocumentNotification::METHOD.into(),
                    DidChangeTextDocumentParams::new(
                        VersionedTextDocumentIdentifier::new(
                            1,
                            TextDocumentIdentifier::new(
                                "file:///tmp/a.muma".parse::<Uri>().unwrap(),
                            ),
                        ),
                        vec![edit],
                    ),
                ),
            ))
            .unwrap();
        if let lsp_server::Message::Notification(dias) = client_conn
            .receiver
            .recv_timeout(Duration::from_secs(1))
            .unwrap()
        {
            assert_eq!(
                dias.method,
                PublishDiagnosticsNotification::METHOD.to_string(),
                "expect diagnostics to be published after edit document"
            );
            let p: PublishDiagnosticsParams = serde_json::from_value(dias.params).unwrap();
            assert_eq!(
                p.diagnostics.len(),
                0,
                "expect empty diagnostics since program should be well typed (the \"highlight test\" we manually send before is overwritten): \n {:?}",
                p.diagnostics
            );
        } else {
            panic!("DIAGNOSTIC NOT RETURNED")
        }

        // hover over term
        client_conn
            .sender
            .send(lsp_server::Message::Request(lsp_server::Request::new(
                2.into(),
                HoverRequest::METHOD.into(),
                HoverParams::new(
                    WorkDoneProgressParams::new(None),
                    TextDocumentPositionParams::new(
                        TextDocumentIdentifier {
                            uri: "file:///tmp/a.muma".parse::<Uri>().unwrap(),
                        },
                        Position::new(0, 2),
                    ),
                ),
            )))
            .unwrap();
        if let lsp_server::Message::Response(hover_type) = client_conn
            .receiver
            .recv_timeout(Duration::from_secs(1))
            .unwrap()
        {
            assert_eq!(
                hover_type.id,
                2.into(),
                "expect hover response to have id of request"
            );
            let h: Hover = serde_json::from_value(hover_type.result.unwrap()).unwrap();
            assert!(
                format!("{:?}", h.contents).contains("Sequence<2 bars of 2/4, keys{x}>"),
                "expect hover response to contain the type of the term (Sequence<2/4, (...)>): \n {:?}",
                h.contents
            );
        } else {
            panic!("HOVER NOT RETURNED")
        }

        // shut down according to LSP (this should not time out)
        client_conn
            .sender
            .send(lsp_server::Message::Request(lsp_server::Request::new(
                3.into(),
                ShutdownRequest::METHOD.into(),
                Value::Null,
            )))
            .unwrap();
        client_conn
            .sender
            .send(lsp_server::Message::Notification(
                lsp_server::Notification::new(ExitNotification::METHOD.into(), Value::Null),
            ))
            .unwrap();

        lsp_thread_handler.join().unwrap();
        timer_s.send(true).unwrap();
    });

    select! {
        recv(timer_r) -> _ => (),
        default(Duration::from_secs(3)) => panic!("LSP TEST TIMED OUT"),
    };
    timer_thread_handler.join().unwrap();
}

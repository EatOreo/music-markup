use crossbeam_channel::select;
use language_server::lsp::lsp::spawn_lsp;
use lsp_server::Connection;
use lsp_types::{
    Diagnostic, DiagnosticSeverity, DidChangeTextDocumentNotification, DidChangeTextDocumentParams,
    DidOpenTextDocumentNotification, DidOpenTextDocumentParams, ExitNotification, Hover,
    HoverParams, HoverRequest, InitializeParams, InitializeRequest, InitializedNotification,
    InitializedParams, LanguageKind, Notification, Position, PublishDiagnosticsNotification,
    PublishDiagnosticsParams, Range, Request, ShutdownRequest, TextDocumentContentChangeEvent,
    TextDocumentContentChangeWholeDocument, TextDocumentIdentifier, TextDocumentItem,
    TextDocumentPositionParams, Uri, VersionedTextDocumentIdentifier, WorkDoneProgressParams,
};
use serde_json::Value;
use std::{thread, time::Duration};

#[test]
fn lsp_integration() {
    let (timer_s, timer_r) = crossbeam_channel::unbounded::<bool>();
    let timer_thread_handler = thread::spawn(move || {
        let (s, _r) = crossbeam_channel::unbounded();
        let (server_conn, client_conn) = Connection::memory();
        let (lsp_thread_handler, _state, lsp_sender) = spawn_lsp(server_conn, s.clone()).unwrap();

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
                        "file:///tmp/a.muke".parse::<Uri>().unwrap(),
                        LanguageKind::new("muke"),
                        1,
                        "|x|xx|".to_owned(),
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
        let dia = Diagnostic::new(
            Range::new(Position::new(0, 1), Position::new(0, 2)),
            Some(DiagnosticSeverity::Information),
            None,
            None,
            None,
            "highlight test".to_owned(),
            None,
            None,
            None,
        );
        lsp_sender.send(language_server::lsp::lsp::NotifyLSP::Diagnostics(
            "file:///tmp/a.muke".parse::<Uri>().unwrap(),
            vec![dia],
        )).unwrap();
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
                p.diagnostics
                    .iter()
                    .any(|d| matches!(d.severity, Some(DiagnosticSeverity::Information))
                        && d.range.start.character == 1
                        && d.range.start.line == 0
                        && d.range.end.character == 2
                        && d.range.end.line == 0 && d.message == "highlight test"),
                "expect highlight diagnostic just send with NotifyLSP::Diagnostics \n {:?}",
                p.diagnostics
            );
        } else {
            panic!("DIAGNOSTIC NOT RETURNED")
        }

        // change document to well typed
        let edit = TextDocumentContentChangeEvent::TextDocumentContentChangeWholeDocument(
            TextDocumentContentChangeWholeDocument::new("|x_|xx|".to_owned()),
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
                                "file:///tmp/a.muke".parse::<Uri>().unwrap(),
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
                            uri: "file:///tmp/a.muke".parse::<Uri>().unwrap(),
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
                format!("{:?}", h.contents).contains("Sequence<2/4"),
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

use crossbeam_channel::select;
use language_server::lsp::lsp::spawn_lsp;
use lsp_server::Connection;
use lsp_types::{
    DiagnosticSeverity, DidChangeTextDocumentNotification, DidChangeTextDocumentParams,
    DidOpenTextDocumentNotification, DidOpenTextDocumentParams, ExitNotification, Hover,
    HoverParams, HoverRequest, InitializeParams, InitializeRequest, InitializedNotification,
    InitializedParams, LanguageKind, Notification, Position, PublishDiagnosticsNotification,
    PublishDiagnosticsParams, Request, ShutdownRequest, TextDocumentContentChangeEvent,
    TextDocumentContentChangeWholeDocument, TextDocumentIdentifier, TextDocumentItem,
    TextDocumentPositionParams, Uri, VersionedTextDocumentIdentifier, WorkDoneProgressParams,
};
use serde_json::Value;
use std::{thread, time::Duration};

#[test]
fn test_lsp() {
    let (timer_s, timer_r) = crossbeam_channel::unbounded::<bool>();
    let timer_thread_handler = thread::spawn(move || {
        let (s, _r) = crossbeam_channel::unbounded();
        let (server_conn, client_conn) = Connection::memory();
        let (lsp_thread_handler, _state, _lsp_sender) = spawn_lsp(server_conn, s.clone()).unwrap();

        client_conn
            .sender .send(lsp_server::Message::Request(lsp_server::Request::new(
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

        if let lsp_server::Message::Notification(dias) = client_conn
            .receiver
            .recv_timeout(Duration::from_secs(1))
            .unwrap()
        {
            assert_eq!(
                dias.method,
                PublishDiagnosticsNotification::METHOD.to_string()
            );
            let p: PublishDiagnosticsParams = serde_json::from_value(dias.params).unwrap();
            assert!(p.diagnostics.iter().any(|d| matches!(
                d.severity,
                Some(DiagnosticSeverity::Error)
            ) && d.range.start.character == 3
                && d.range.start.line == 0
                && d.range.end.character == 5
                && d.range.end.line == 0));
        } else {
            panic!("DIAGNOSTIC NOT RETURNED")
        }

        let edit = TextDocumentContentChangeEvent::TextDocumentContentChangeWholeDocument(
            TextDocumentContentChangeWholeDocument::new("|xx|xx|".to_owned()),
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
                PublishDiagnosticsNotification::METHOD.to_string()
            );
            let p: PublishDiagnosticsParams = serde_json::from_value(dias.params).unwrap();
            assert_eq!(p.diagnostics.len(), 0);
        } else {
            panic!("DIAGNOSTIC NOT RETURNED")
        }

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
            assert_eq!(hover_type.id, 2.into());
            let h: Hover = serde_json::from_value(hover_type.result.unwrap()).unwrap();
            assert!(format!("{:?}", h.contents).contains("Sequence 2/4"));
        } else {
            panic!("HOVER NOT RETURNED")
        }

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

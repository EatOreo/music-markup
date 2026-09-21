use std::{thread, time::Duration};
use language_server::lsp::lsp::spawn_language_server;
use lsp_server::Connection;
use lsp_types::{
    DidOpenTextDocumentNotification, DidOpenTextDocumentParams, ExitNotification, InitializeParams,
    InitializeRequest, InitializedNotification, InitializedParams, LanguageKind, Notification,
    PublishDiagnosticsNotification, Request, ShutdownRequest, TextDocumentItem, Uri,
};
use serde_json::Value;

#[test]
fn test_lsp() {
    let (s, _r) = crossbeam_channel::unbounded();
    let (server_conn, client_conn) = Connection::memory();
    let thread_handler = thread::spawn(move || {
        let (lsp_thread_handler, _state, _lsp_sender) =
            spawn_language_server(server_conn, s.clone()).unwrap();

        lsp_thread_handler.join().unwrap();
    });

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

    if let lsp_server::Message::Notification(dia) = client_conn
        .receiver
        .recv_timeout(Duration::from_secs(1))
        .unwrap()
    {
        assert_eq!(
            dia.method,
            PublishDiagnosticsNotification::METHOD.to_string()
        )
    } else {
        panic!("diagnostic not returned")
    }

    client_conn
        .sender
        .send(lsp_server::Message::Request(lsp_server::Request::new(
            2.into(),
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

    thread_handler.join().unwrap();
}

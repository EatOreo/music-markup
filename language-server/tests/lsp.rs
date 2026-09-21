// use language_server::lsp;

use language_server::lsp::lsp::spawn_language_server;
use lsp_server::Connection;

#[test]
fn test_lsp() {
    let (s, _r) = crossbeam_channel::unbounded();
    let (server_conn, client_conn) = Connection::memory();
    let (_lsp_thread_handler, _state, _lsp_sender) =
        spawn_language_server(server_conn, s.clone()).unwrap();
    
    // client_conn.sender.send(lsp_server::Message::Notification(()))
}
use crate::{
    state::{Doc, SyncState},
    util::point_to_position,
};
use crossbeam_channel::{Sender, select};
use lsp_server::Message;
use lsp_types::{
    Diagnostic, Notification, PublishDiagnosticsNotification, PublishDiagnosticsParams, Range, Uri,
};
use std::{
    fs::File,
    io::BufReader,
    panic,
    thread::{self, JoinHandle},
};

pub enum NotifyEngine {
    StartStop,
    Shutdown,
}

pub fn spawn_sound_engine(
    state: SyncState,
    lsp_sender: Sender<Message>,
) -> (JoinHandle<()>, Sender<NotifyEngine>) {
    let (s, r) = crossbeam_channel::unbounded();

    let handler = thread::spawn(move || {
        let mut playing = false;
        let mut beat = 0;
        let sink_handle =
            rodio::DeviceSinkBuilder::open_default_sink().expect("open default audio stream");
        loop {
            if !playing {
                match r.recv() {
                    Ok(NotifyEngine::StartStop) => playing = true,
                    Ok(NotifyEngine::Shutdown) => break,
                    Err(err) => panic!("{}", err),
                }
            } else {
                //play!
                {
                    if let Ok(state) = state.read() {
                        let (uri, doc) =
                            match state.docs.iter().collect::<Vec<(&Uri, &Doc)>>().get(0) {
                                Some((uri, doc)) => (*uri, *doc),
                                None => continue,
                            };
                        let root = doc.tree.root_node();
                        if let Some(node) = root
                            .named_child(0)
                            .and_then(|s| s.named_child(if beat % 8 < 4 { 0 } else { 1 }))
                            .and_then(|s| s.named_child(beat % 4))
                        {
                            if node.grammar_name() == "hit" {
                                let file = BufReader::new(
                                    File::open("../samples/NY_PREKICK.wav").unwrap(),
                                );
                                let _player = rodio::play(&sink_handle.mixer(), file).unwrap();
                                let dia = Diagnostic {
                                    range: Range::new(
                                        point_to_position(node.start_position()).unwrap(),
                                        point_to_position(node.end_position()).unwrap(),
                                    ),
                                    severity: Some(lsp_types::DiagnosticSeverity::Information),
                                    code: None,
                                    code_description: None,
                                    source: None,
                                    message: "swag".to_owned(),
                                    tags: None,
                                    related_information: None,
                                    data: None,
                                };
                                let _ = lsp_sender.send(Message::Notification(
                                    lsp_server::Notification::new(
                                        PublishDiagnosticsNotification::METHOD.into(),
                                        PublishDiagnosticsParams {
                                            uri: uri.clone(),
                                            version: None,
                                            diagnostics: vec![dia],
                                        },
                                    ),
                                ));
                                std::thread::sleep(std::time::Duration::from_millis(380));
                            } else {
                                std::thread::sleep(std::time::Duration::from_millis(380));
                            }
                        }
                    }
                }
                beat += 1;
                select! {
                    recv(r) -> msg => match msg {
                        Ok(NotifyEngine::StartStop) => playing = false,
                        Ok(NotifyEngine::Shutdown) => break,
                        Err(err) => panic!("{}", err),
                    },
                    default => continue,
                }
            }
        }
    });

    (handler, s)
}

use crate::{
    shared::state::{Doc, SyncState},
    shared::util::point_to_position,
};
use crossbeam_channel::{Receiver, Sender};
use lsp_server::Message;
use lsp_types::{
    Diagnostic, Notification, PublishDiagnosticsNotification, PublishDiagnosticsParams, Range, Uri,
};
use rodio::{MixerDeviceSink, Player};
use std::{
    fs::File,
    io::BufReader,
    panic,
    thread::{self, JoinHandle},
};
use tree_sitter::Node;

pub enum NotifyEngine {
    Start,
    Stop,
    Shutdown,
}

pub fn spawn_sound_engine(
    state: SyncState,
    lsp_sender: Sender<Message>,
) -> (JoinHandle<()>, Sender<NotifyEngine>) {
    let (s, r) = crossbeam_channel::unbounded();

    let handler = thread::spawn(move || {
        let mut beat = 0;
        let sink_handle =
            rodio::DeviceSinkBuilder::open_default_sink().expect("open default audio stream");
        loop {
            match r.recv() {
                Ok(NotifyEngine::Start) => if play_loop(&mut beat, &state, &sink_handle, &lsp_sender, &r) {break},
                Ok(NotifyEngine::Stop) => continue,
                Ok(NotifyEngine::Shutdown) => break,
                Err(err) => panic!("{}", err),
            }
        }
    });

    (handler, s)
}

fn play_loop(
    beat: &mut u32,
    state: &SyncState,
    sink_handle: &MixerDeviceSink,
    lsp_sender: &Sender<Message>,
    r: &Receiver<NotifyEngine>,
) -> bool {
    // TODO: create player here!
    loop {
        // active loop:
        //  if sound is queued to play soon:
        //      busy sleep until queued and play it
        //  check receiver if told to stop
        {
            if let Ok(state) = state.read() {
                let (uri, doc) = match state.docs.iter().collect::<Vec<(&Uri, &Doc)>>().get(0) {
                    Some((uri, doc)) => (*uri, *doc),
                    None => continue,
                };
                let root = doc.tree.root_node();
                if let Some(node) = root
                    .named_child(0)
                    .and_then(|s| s.named_child(if *beat % 8 < 4 { 0 } else { 1 }))
                    .and_then(|s| s.named_child(*beat % 4))
                {
                    if node.grammar_name() == "hit" {
                        let _player = play_node(uri, &node, &sink_handle, &lsp_sender);
                        std::thread::sleep(std::time::Duration::from_millis(380));
                    } else {
                        std::thread::sleep(std::time::Duration::from_millis(380));
                    }
                }
            }
        }
        *beat += 1;
        if let Ok(not) = r.try_recv() {
            match not {
                NotifyEngine::Start => continue,
                NotifyEngine::Stop => return false,
                NotifyEngine::Shutdown => return true,
            }
        }
    }
}

fn play_node(
    uri: &Uri,
    node: &Node,
    sink_handle: &MixerDeviceSink,
    lsp_sender: &Sender<Message>,
) -> Player {
    let file = BufReader::new(File::open("../samples/NY_PREKICK.wav").unwrap());
    let player = rodio::play(&sink_handle.mixer(), file).unwrap();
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
    let _ = lsp_sender.send(Message::Notification(lsp_server::Notification::new(
        PublishDiagnosticsNotification::METHOD.into(),
        PublishDiagnosticsParams {
            uri: uri.clone(),
            version: None,
            diagnostics: vec![dia],
        },
    )));
    player
}

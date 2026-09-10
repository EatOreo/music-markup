pub mod instrument;
use crate::{
    language::{
        Term,
        type_system::{Type, types},
    }, shared::{
        state::{Doc, ServerState, SyncState},
        util::point_to_position,
    }, sound_engine::instrument::{DefaultKit, Instrument},
};
use crossbeam_channel::{Receiver, Sender};
use lsp_server::Message;
use lsp_types::{
    Diagnostic, Notification, PublishDiagnosticsNotification, PublishDiagnosticsParams, Range, Uri,
};
use rodio::{MixerDeviceSink, Source};
use std::{
    panic,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
    vec,
};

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
        let mut g_beat = 0;
        let sink_handle =
            rodio::DeviceSinkBuilder::open_default_sink().expect("open default audio stream");
        loop {
            match r.recv() {
                Ok(NotifyEngine::Start) => {
                    if play_loop(&mut g_beat, &state, &sink_handle, &lsp_sender, &r) {
                        break;
                    }
                }
                Ok(NotifyEngine::Stop) => continue,
                Ok(NotifyEngine::Shutdown) => break,
                Err(err) => panic!("{}", err),
            }
        }
    });

    (handler, s)
}

fn play_loop(
    g_beat: &mut u32,
    state: &SyncState,
    sink_handle: &MixerDeviceSink,
    lsp_sender: &Sender<Message>,
    r: &Receiver<NotifyEngine>,
) -> bool {
    let kit = DefaultKit::new();
    let player = rodio::Player::connect_new(&sink_handle.mixer());

    let millis_per_beat = Duration::from_millis(380);
    let wait_threshold = Duration::from_millis(100);
    let mut last = Instant::now();
    loop {
        if Instant::now() > last + wait_threshold {
            let hit = { state.read().ok().and_then(|state| eval_hits(&state, g_beat)) };

            if let Some((_, _, key)) = hit {
                let source = kit.play_key(&key);
                // schedule sound
                player.append(
                    source
                        .delay(millis_per_beat - (Instant::now() - last))
                        .take_duration(millis_per_beat),
                )
            }

            thread::sleep(millis_per_beat - (Instant::now() - last));
            last = last + millis_per_beat;

            if let Some((uri, range, _)) = hit {
                play_diagnostic(&uri, range, lsp_sender);
            }

            *g_beat += 1;
        }

        if let Ok(not) = r.try_recv() {
            match not {
                NotifyEngine::Start => continue,
                NotifyEngine::Stop => return false,
                NotifyEngine::Shutdown => return true,
            }
        }
    }
}

fn eval_hits(state: &ServerState, g_beat: &u32) -> Option<(Uri, Range, char)> {
    let docs = state.docs.iter().collect::<Vec<(&Uri, &Doc)>>();
    let (uri, doc) = docs.get(0)?;
    let seq_app = doc.tree.root_node().named_child(0)?;
    let Type::Playable = types(seq_app, &mut vec![], &doc._body)? else {
        return None;
    };
    let Term::SeqApp(seq_app) = Term::from(seq_app) else {
        return None;
    };
    let Type::Sequence(sig, _keys) = types(seq_app.right(), &mut vec![], &doc._body)? else {
        return None;
    };
    let Term::Sequence(seq) = Term::from(seq_app.right()) else {
        return None;
    };
    let bars = seq.bars();
    let len: u32 = bars.len().try_into().ok()?;
    let bar = g_beat % (len * sig) / sig;
    let _beat = g_beat % sig;
    let beat = seq.bar(bar).and_then(|b| b.beat(_beat))?;

    if let Some(key) = beat.hit(&doc._body) {
        Some((
            (*uri).clone(),
            Range::new(
                point_to_position(beat.node.start_position()).unwrap(),
                point_to_position(beat.node.end_position()).unwrap(),
            ),
            key,
        ))
    } else {
        None
    }
}

fn play_diagnostic(uri: &Uri, range: Range, lsp_sender: &Sender<Message>) {
    let dia = Diagnostic {
        range: range,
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
}

use crate::{
    language::{
        Term,
        type_system::{Type, types},
    },
    shared::{
        state::{Doc, ServerState, SyncState},
        util::point_to_position,
    },
};
use crossbeam_channel::{Receiver, Sender};
use lsp_server::Message;
use lsp_types::{
    Diagnostic, Notification, PublishDiagnosticsNotification, PublishDiagnosticsParams, Range, Uri,
};
use rodio::{Decoder, MixerDeviceSink, Source, source::SineWave};
use std::{
    fs::File,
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
        let mut beat = 0;
        let sink_handle =
            rodio::DeviceSinkBuilder::open_default_sink().expect("open default audio stream");
        loop {
            match r.recv() {
                Ok(NotifyEngine::Start) => {
                    if play_loop(&mut beat, &state, &sink_handle, &lsp_sender, &r) {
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
    beat: &mut u32,
    state: &SyncState,
    sink_handle: &MixerDeviceSink,
    lsp_sender: &Sender<Message>,
    r: &Receiver<NotifyEngine>,
) -> bool {
    let kick_file = File::open("../samples/NY_PREKICK.wav").unwrap();
    let kick_source = Decoder::try_from(kick_file).unwrap().buffered();
    let snare_file = File::open("../samples/GSHS_SNR.wav").unwrap();
    let snare_source = Decoder::try_from(snare_file).unwrap().buffered();
    let hihat_file = File::open("../samples/AGSH_HAT_4.wav").unwrap();
    let hihat_source = Decoder::try_from(hihat_file).unwrap().buffered();
    let player = rodio::Player::connect_new(&sink_handle.mixer());

    let millis_per_beat = Duration::from_millis(380);
    let wait_threshold = Duration::from_millis(100);
    let mut last = Instant::now();
    loop {
        if Instant::now() > last + wait_threshold {
            let hit = { state.read().ok().and_then(|state| read_hits(&state, beat)) };

            if let Some((_, _, key)) = hit {
                let source: Box<dyn Source + Send + 'static> = match key { // Box can be avoided if all cases return file source
                    'k' => Box::new(kick_source.clone()),
                    's' => Box::new(snare_source.clone()),
                    'h' => Box::new(hihat_source.clone()),
                    _ => Box::new(SineWave::new(440.0)),
                };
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

            *beat += 1;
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

fn read_hits(state: &ServerState, beat: &u32) -> Option<(Uri, Range, char)> {
    let docs = state.docs.iter().collect::<Vec<(&Uri, &Doc)>>();
    let (uri, doc) = docs.get(0)?;
    let seq = doc.tree.root_node().named_child(0)?;
    let Type::Sequence(sig) = types(seq, &mut vec![], &doc._body)? else {
        return None;
    };
    let Term::Sequence(seq_wrap) = Term::from(seq) else {
        return None;
    };
    let bars = seq_wrap.bars();
    let len: u32 = bars.len().try_into().ok()?;
    let bar = beat % (len * sig) / sig;
    let _beat = beat % sig;
    let node = seq.named_child(bar).and_then(|s| s.named_child(_beat))?;

    if node.grammar_name() == "hit" {
        let key = doc._body[node.byte_range()].chars().next()?;
        Some((
            (*uri).clone(),
            Range::new(
                point_to_position(node.start_position()).unwrap(),
                point_to_position(node.end_position()).unwrap(),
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

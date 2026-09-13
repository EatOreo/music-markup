pub mod instrument;
use crate::{
    language::{
        Term,
        type_system::{Type, types},
    },
    lsp::NotifyLSP,
    shared::{
        state::{Doc, ServerState, SyncState},
        util::point_to_position,
    },
    sound_engine::instrument::{DefaultKit, Instrument},
};
use crossbeam_channel::{Receiver, Sender};
use lsp_types::{Diagnostic, Range, Uri};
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
    lsp_sender: Sender<NotifyLSP>,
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
    lsp_sender: &Sender<NotifyLSP>,
    r: &Receiver<NotifyEngine>,
) -> bool {
    let kit = DefaultKit::new();
    let player = rodio::Player::connect_new(&sink_handle.mixer());

    let millis_per_beat = Duration::from_millis(380);
    let wait_threshold = Duration::from_millis(100);
    let mut last = Instant::now();
    loop {
        if Instant::now() > last + wait_threshold {
            let (uri, hits) = {
                state
                    .read()
                    .ok()
                    .and_then(|state| eval_hits(&state, g_beat))
            }
            .unwrap();

            let key_hits: Vec<char> = hits.iter().filter_map(|h| h.map(|(_, key)| key)).collect();
            if let Some(key) = key_hits.get(0) {
                let mut source = kit.play_key(&key);
                for key in key_hits.iter().skip(1) {
                    source = Box::new(source.mix(kit.play_key(key)));
                }
                // schedule sound
                player.append(
                    source
                        .delay(millis_per_beat - (Instant::now() - last))
                        .take_duration(millis_per_beat),
                )
            }

            thread::sleep(millis_per_beat - (Instant::now() - last));
            last = last + millis_per_beat;

            let ranges = hits.iter().filter_map(|h| h.map(|(range, _)| range)).collect();
            play_diagnostic(&uri, ranges, lsp_sender);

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

fn eval_hits(state: &ServerState, g_beat: &u32) -> Option<(Uri, Vec<Option<(Range, char)>>)> {
    let docs = state.docs.iter().collect::<Vec<(&Uri, &Doc)>>();
    let (uri, doc) = docs.get(0)?;
    let seq_app = doc.tree.root_node().named_child(0)?;
    let Type::Playable = types(seq_app, &mut vec![], &doc.body)? else {
        return None;
    };
    let Term::SeqApp(seq_app) = Term::from(seq_app) else {
        return None;
    };
    let Type::Sequence(sig, _keys) = types(seq_app.right(), &mut vec![], &doc.body)? else {
        return None;
    };
    let seqs = match Term::from(seq_app.right()) {
        Term::Sequence(seq) => vec![seq],
        Term::SequenceList(seq_list) => {
            let mut seqs = vec![];
            for s in seq_list.seqs() {
                if let Term::Sequence(seq) = Term::from(s) {
                    seqs.push(seq);
                } else {
                    return None;
                }
            }
            seqs
        }
        _ => return None,
    };
    Some((
        (*uri).clone(),
        seqs.iter()
            .map(|seq| {
                let bars = seq.bars();
                let len: u32 = bars.len().try_into().ok().unwrap();
                let bar = g_beat % (len * sig) / sig;
                let _beat = g_beat % sig;
                let beat = seq.bar(bar).and_then(|b| b.beat(_beat)).unwrap();

                if let Some(key) = beat.hit(&doc.body) {
                    Some((
                        Range::new(
                            point_to_position(beat.node.start_position()).unwrap(),
                            point_to_position(beat.node.end_position()).unwrap(),
                        ),
                        key,
                    ))
                } else {
                    None
                }
            })
            .collect(),
    ))
}

fn play_diagnostic(uri: &Uri, ranges: Vec<Range>, lsp_sender: &Sender<NotifyLSP>) {
    let dias = ranges.iter().map(|range| Diagnostic {
        range: *range,
        severity: Some(lsp_types::DiagnosticSeverity::Information),
        code: None,
        code_description: None,
        source: None,
        message: "swag".to_owned(),
        tags: None,
        related_information: None,
        data: None,
    });
    let _ = lsp_sender.send(NotifyLSP::Diagnostics(uri.clone(), dias.collect()));
}

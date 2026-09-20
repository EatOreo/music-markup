pub mod eval_hits;
pub mod instrument;
use crate::{
    lsp::NotifyLSP, shared::{state::SyncState, util::point_to_position}, sound_engine::instrument::{BufferedFileCache, Instrument, NodeInstrument},
};
use crossbeam_channel::{Receiver, Sender};
use lsp_types::{Diagnostic, Range, Uri};
use rodio::{MixerDeviceSink, Source};
use tree_sitter::Node;
use std::{
    cell::RefCell,
    collections::HashMap,
    panic,
    rc::Rc,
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
    let buffered_file_source_cache: BufferedFileCache = Rc::new(RefCell::new(HashMap::new()));
    let player = rodio::Player::connect_new(&sink_handle.mixer());

    let millis_per_beat = Duration::from_micros((60 * 1_000_002) / 158); // BPM 158
    let wait_threshold = millis_per_beat - Duration::from_millis(200);
    let mut last = Instant::now();
    let mut highlighted_ranges = vec![];
    loop {
        if Instant::now() > last + wait_threshold {
            let hits: Option<(Uri, (NodeInstrument, Vec<(char, u32, Range)>))> = {
                state.read().ok().and_then(|state| {
                    let mut errors = vec![];
                    let (uri, doc) = state.active_doc()?;
                    let eval = eval_hits::eval_hits(
                        doc,
                        g_beat,
                        Rc::clone(&buffered_file_source_cache),
                        &mut errors,
                    )
                    .map(|hits| (uri.clone(), hits));
                    if errors.len() > 0 {error_diagnostics(uri, &errors, lsp_sender);}
                    eval
                })
            };
            if let Some((uri, (inst, plays))) = hits {
                if let Some((key, _length, _range)) = plays.get(0) {
                    let mut source = inst.play_key(key);
                    for (key, _length, _range) in plays.iter().skip(1) {
                        source = Box::new(source.mix(inst.play_key(key)));
                    }
                    // schedule sound
                    player.append( // TODO: how to sync?
                        source.delay(millis_per_beat - (Instant::now() - last))
                            .take_duration(millis_per_beat)
                            .fade_out(millis_per_beat),
                    )
                }
                for (_, length, range) in plays.iter() {
                    highlighted_ranges.push((*g_beat + *length - 1, *range));
                }
                highlighted_ranges.sort_unstable_by_key(|(last_beat, _)| *last_beat);
                highlighted_ranges.reverse();
                while highlighted_ranges.pop_if(|(lb, _)| lb < g_beat).is_some() {}
                thread::sleep(millis_per_beat - (Instant::now() - last));
                play_diagnostics(
                    &uri,
                    highlighted_ranges.iter().map(|(_, r)| *r).collect(),
                    lsp_sender,
                );
                *g_beat += 1;
            }
            // if we don't always update last we keep acquiring the state lock
            last += millis_per_beat;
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

fn play_diagnostics(uri: &Uri, ranges: Vec<Range>, lsp_sender: &Sender<NotifyLSP>) {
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

fn error_diagnostics<'a>(uri: &Uri, errors: &Vec<(Node<'a>, String)>, lsp_sender: &Sender<NotifyLSP>) {
    let dias = errors
        .iter()
        .map(|err| Diagnostic {
            range: Range::new(
                point_to_position(err.0.start_position()).unwrap(),
                point_to_position(err.0.end_position()).unwrap(),
            ),
            severity: Some(lsp_types::DiagnosticSeverity::Error),
            code: None,
            code_description: None,
            source: None,
            message: err.1.clone(),
            tags: None,
            related_information: None,
            data: None,
        });
    let _ = lsp_sender.send(NotifyLSP::Diagnostics(uri.clone(), dias.collect()));
}
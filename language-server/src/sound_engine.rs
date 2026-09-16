pub mod instrument;
use crate::{
    language::{
        Term,
        type_system::{Type, types},
    },
    lsp::NotifyLSP,
    shared::{
        state::{Doc, SyncState},
        util::point_to_position,
    },
    sound_engine::instrument::{BufferedFileCache, Instrument, NodeInstrument},
};
use crossbeam_channel::{Receiver, Sender};
use lsp_types::{Diagnostic, Range, Uri};
use rodio::{MixerDeviceSink, Source};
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
    let wait_threshold = Duration::from_millis(100);
    let mut last = Instant::now();
    loop {
        if Instant::now() > last + wait_threshold {
            let hits = {
                state.read().ok().and_then(|state| {
                    state.active_doc().and_then(|(uri, doc)| {
                        eval_hits(doc, g_beat, Rc::clone(&buffered_file_source_cache))
                            .map(|hits| (uri.clone(), hits))
                    })
                })
            };
            if let Some((uri, (inst, ranges, key_hits))) = hits {
                if let Some(key) = key_hits.get(0) {
                    let mut source = inst.play_key(key);
                    for key in key_hits.iter().skip(1) {
                        source = Box::new(source.mix(inst.play_key(key)));
                    }
                    // schedule sound
                    player.append(
                        source
                            .delay(millis_per_beat - (Instant::now() - last))
                            .take_duration(millis_per_beat)
                            .fade_out(millis_per_beat),
                    )
                }
                thread::sleep(millis_per_beat - (Instant::now() - last));
                play_diagnostic(&uri, ranges, lsp_sender);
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

fn eval_hits<'a>(
    doc: &'a Doc,
    g_beat: &u32,
    buffered_file_source_cache: BufferedFileCache,
) -> Option<(NodeInstrument, Vec<Range>, Vec<char>)> {
    let seq_app = doc.tree.root_node().named_child(0)?;
    // TODO: should engine know about types? how do else do we ensure defined behaviour?
    // three recursive functions:
    //      1 takes seq_app nodewrap and returns sources and how long they should be scheduled
    //      2 takes seq nodewrap(or seq_mix) (right side) returns all keys played and how long
    //      3 takes inst nodewrap (left side) and keys played, returns all sources given keys
    let Type::Playable = types(seq_app, &mut vec![], &doc.body)? else {
        return None;
    };
    let Term::SeqApp(seq_app) = Term::from(seq_app) else {
        return None;
    };
    let Type::Instrument(_) = types(seq_app.left(), &mut vec![], &doc.body)? else {
        return None;
    };
    let Term::Instrument(inst) = Term::from(seq_app.left()) else {
        return None;
    };
    let inst = NodeInstrument::try_make(inst, &doc.body, buffered_file_source_cache, &mut vec![])?; // TODO: pass these errors to lsp
    let Type::Sequence(sig, _keys) = types(seq_app.right(), &mut vec![], &doc.body)? else {
        return None;
    };
    let seqs = match Term::from(seq_app.right()) {
        Term::Sequence(seq) => vec![seq],
        Term::SeqMix(seq_mix) => {
            let mut seqs = vec![];
            for s in seq_mix.seqs() {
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

    let (ranges, key_hits) = seqs
        .iter()
        .filter_map(|seq| {
            let bars = seq.bars();
            let len: u32 = bars.len().try_into().ok()?;
            let bar = g_beat % (len * sig) / sig;
            let _beat = g_beat % sig;
            let beat = seq.bar(bar).and_then(|b| b.beat(_beat))?;

            if let Some(key) = beat.hit(&doc.body) {
                Some((
                    Range::new(
                        point_to_position(beat.node.start_position()).ok()?,
                        point_to_position(beat.node.end_position()).ok()?,
                    ),
                    key,
                ))
            } else {
                None
            }
        })
        .collect();
    Some((inst, ranges, key_hits))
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


use crate::{
    lsp::lsp::NotifyLSP, shared::state::SyncState, sound_engine::{eval_hits::eval_hits, instrument::{BufferedFileCache, Instrument, NodeInstrument, SourceBox}, se_diagnostics::{error_diagnostics, play_diagnostics}},
};
use crossbeam_channel::{Receiver, Sender};
use lsp_types::{Range, Uri};
use rodio::{MixerDeviceSink, SampleRate, Source, source::Zero};
use std::{
    cell::RefCell, collections::HashMap, num::NonZero, panic, rc::Rc, thread::{self, JoinHandle}, time::{Duration, Instant}, vec,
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
    let mut last = Instant::now() - millis_per_beat;
    let mut highlighted_ranges = vec![];
    loop {
        if Instant::now() > last + wait_threshold {
            let hits: Option<(Uri, (NodeInstrument, Vec<(char, u32, Range)>))> = {
                state.read().ok().and_then(|state| {
                    let mut errors = vec![];
                    let (uri, doc) = state.active_doc()?;
                    let eval = eval_hits(
                        doc,
                        g_beat,
                        Rc::clone(&buffered_file_source_cache),
                        &mut errors,
                    )
                    .map(|hits| (uri.clone(), hits));
                    if errors.len() > 0 {
                        error_diagnostics(uri, &errors, lsp_sender);
                    }
                    eval
                })
            };
            if let Some((uri, (inst, plays))) = hits {
                let mut source: SourceBox = Box::new(Zero::new(NonZero::new(2).unwrap(), SampleRate::new(44_100).unwrap()));
                for (key, _length, _range) in plays.iter() {
                    source = Box::new(source.mix(inst.play_key(key)));
                }
                // TODO: how to sync?
                // assert player.len() <= 1 else take longer duration
                let playing = player.len() == 1;
                // schedule sound
                player.append(source.take_duration(millis_per_beat));
                for (_, length, range) in plays.iter() {
                    highlighted_ranges.push((*g_beat + *length - 1, *range));
                }
                highlighted_ranges.sort_unstable_by_key(|(last_beat, _)| *last_beat);
                highlighted_ranges.reverse();
                while highlighted_ranges.pop_if(|(lb, _)| lb < g_beat).is_some() {}
                if playing {thread::sleep(millis_per_beat - (player.get_pos()))};
                play_diagnostics(
                    &uri,
                    highlighted_ranges.iter().map(|(_, r)| *r).collect(),
                    lsp_sender,
                );
                *g_beat += 1;
            }
            // if we don't always update last we keep acquiring the state lock
            last = Instant::now();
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


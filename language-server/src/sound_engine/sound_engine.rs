use crate::{
    Module, NotifyTUI, lsp::lsp::NotifyLSP, common::state::SyncState, sound_engine::{
        eval_playable::eval_playable,
        instrument::{BufferedFileCache, Instrument, NodeInstrument},
        se_diagnostics::{error_diagnostics, play_diagnostics},
    },
};
use crossbeam_channel::{Receiver, Sender};
use lsp_types::{Range, Uri};
use rodio::{MixerDeviceSink, Source, source::Zero};
use std::{
    cell::RefCell, collections::HashMap, num::NonZero, rc::Rc, thread::{self, JoinHandle}, time::Duration, vec,
};

pub enum NotifyEngine {
    Start,
    Stop,
    Shutdown,
}

pub fn spawn_sound_engine(
    state: SyncState,
    lsp_sender: Sender<NotifyLSP>,
    tui_sender: Sender<NotifyTUI>
) -> (JoinHandle<()>, Sender<NotifyEngine>) {
    let (s, r) = crossbeam_channel::unbounded();

    let handler = thread::spawn(move || {
        let _ = tui_sender.send(NotifyTUI::Log(Module::SE, "sound engine spawned".to_owned()));
        let sink_handle =
            rodio::DeviceSinkBuilder::open_default_sink().expect("open default audio stream");
        loop {
            match r.recv() {
                Ok(NotifyEngine::Start) => {
                    let _ = tui_sender.send(NotifyTUI::Log(Module::SE, "start playing".to_owned()));
                    if play_loop(&state, &sink_handle, &lsp_sender, &tui_sender, &r) {
                        break;
                    }
                }
                Ok(NotifyEngine::Stop) => continue,
                Ok(NotifyEngine::Shutdown) => break,
                Err(err) => {let _ = tui_sender.send(NotifyTUI::Log(Module::SE, format!("{}", err)));},
            }
        }
    });

    (handler, s)
}

fn play_loop(
    state: &SyncState,
    sink_handle: &MixerDeviceSink,
    lsp_sender: &Sender<NotifyLSP>,
    tui_sender: &Sender<NotifyTUI>,
    r: &Receiver<NotifyEngine>,
) -> bool {
    let buffered_file_source_cache: BufferedFileCache = Rc::new(RefCell::new(HashMap::new()));
    let (controller, mixer) =
        rodio::mixer::mixer(NonZero::new(2).unwrap(), NonZero::new(44_100).unwrap());
    let player = rodio::Player::connect_new(&sink_handle.mixer());
    let zero_source = Zero::new(NonZero::new(2).unwrap(), NonZero::new(44_100).unwrap());
    controller.add(zero_source);
    player.append(mixer);

    let mut g_beat = 0;
    let millis_per_beat = Duration::from_micros((60 * 1_000_002) / 158); // BPM 158
    let wait_threshold = millis_per_beat - Duration::from_millis(20);
    let mut highlighted_ranges = vec![];
    loop {
        let beat_starts = millis_per_beat * g_beat;
        if player.get_pos() + wait_threshold > beat_starts {
            // check if sounds to play
            let hits: Option<(Uri, (NodeInstrument, Vec<(char, NonZero<u32>, Range)>))> = {
                state.read().ok().and_then(|state| {
                    let mut errors = vec![];
                    let (uri, doc) = state.active_doc()?;
                    let eval = eval_playable(
                        doc,
                        &g_beat,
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
                for (key, duration, _) in plays.iter() {
                    // schedule sound
                    let player_pos = player.get_pos();
                    if player_pos < beat_starts {
                        controller.add(
                            inst.play_key(key)
                                .take_duration(millis_per_beat * (*duration).get())
                                .delay(beat_starts - player_pos),
                        );
                    } else if (player_pos - beat_starts) > millis_per_beat {
                        g_beat += 1;
                        continue;
                    } else {
                        controller.add(
                            inst.play_key(key)
                                .take_duration(millis_per_beat * (*duration).get() - (player_pos - beat_starts)),
                        );
                    }
                }

                // highlight played ranges in document
                for (_, duration, range) in plays.iter() {
                    highlighted_ranges.push((g_beat + (*duration).get() - 1, *range));
                }
                highlighted_ranges.sort_unstable_by_key(|(last_beat, _)| *last_beat);
                highlighted_ranges.reverse();
                while highlighted_ranges.pop_if(|(lb, _)| *lb < g_beat).is_some() {}
                let player_pos = player.get_pos();
                if player_pos < beat_starts {
                    thread::sleep(beat_starts - player_pos)
                };
                play_diagnostics(
                    &uri,
                    highlighted_ranges.iter().map(|(_, r)| *r).collect(),
                    lsp_sender,
                );
                g_beat += 1;
            }
        }

        if let Ok(not) = r.try_recv() {
            match not {
                NotifyEngine::Start => continue,
                NotifyEngine::Stop => {
                    let _ = tui_sender.send(NotifyTUI::Log(Module::SE, "stop playing".to_owned()));
                    return false
                },
                NotifyEngine::Shutdown => return true,
            }
        }
    }
}

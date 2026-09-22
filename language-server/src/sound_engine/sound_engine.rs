use crate::{
    Module, NotifyTUI,
    common::state::SyncState,
    lsp::lsp::NotifyLSP,
    sound_engine::{
        instrument::{BufferedFileCache, Instrument},
        se_diagnostics::{error_diagnostics, play_diagnostics},
        semantics::{Value, eval},
    },
};
use crossbeam_channel::{Receiver, Sender};
use rodio::{MixerDeviceSink, Source, source::Zero};
use std::{
    cell::RefCell,
    collections::HashMap,
    num::NonZero,
    rc::Rc,
    thread::{self, JoinHandle},
    time::Duration,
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
    tui_sender: Sender<NotifyTUI>,
) -> (JoinHandle<()>, Sender<NotifyEngine>) {
    let (s, r) = crossbeam_channel::unbounded();

    let handler = thread::spawn(move || {
        let _ = tui_sender.send(NotifyTUI::Log(
            Module::SE,
            "sound engine spawned".to_owned(),
        ));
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
                Err(err) => {
                    let _ = tui_sender.send(NotifyTUI::Log(Module::SE, format!("{}", err)));
                }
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
            let uri = {
                // check if sounds to play
                let state = state.read().unwrap();
                if let Some((uri, doc)) = state.active_doc()
                    && let Some(root) = doc.tree.root_node().named_child(0)
                {
                    // schedule sound
                    match eval(root, &doc.body, &g_beat, &buffered_file_source_cache) {
                        Ok(Value::Play(inst, key_hits)) => {
                            for h in key_hits {
                                let player_pos = player.get_pos();
                                if player_pos < beat_starts {
                                    controller.add(
                                        inst.play_key(&h.key)
                                            .take_duration(millis_per_beat * h.duration.get())
                                            .delay(beat_starts - player_pos),
                                    );
                                } else if (player_pos - beat_starts) > millis_per_beat {
                                    g_beat += 1;
                                    continue;
                                } else {
                                    controller.add(inst.play_key(&h.key).take_duration(
                                        millis_per_beat * h.duration.get()
                                            - (player_pos - beat_starts),
                                    ));
                                }
                                highlighted_ranges
                                    .push((g_beat + h.duration.get() - 1, h.document_range));
                            }
                        }
                        Err(err) => {
                            error_diagnostics(uri, &vec![(root, format! {"{}", err})], lsp_sender)
                        }
                        _ => error_diagnostics(
                            uri,
                            &vec![(root, "this term can not be played".to_owned())],
                            lsp_sender,
                        ),
                    }
                    Some(uri.clone())
                } else {
                    None
                }
            };

            // highlight played ranges in document
            highlighted_ranges.sort_unstable_by_key(|(last_beat, _)| *last_beat);
            highlighted_ranges.reverse();
            while highlighted_ranges.pop_if(|(lb, _)| *lb < g_beat).is_some() {}
            let player_pos = player.get_pos();
            if player_pos < beat_starts {
                thread::sleep(beat_starts - player_pos)
            };
            if let Some(uri) = uri {
                // TODO: this is wrong the uri should be saved in the higlihted_ranges instead (maybe it should be a map)
                play_diagnostics(
                    &uri,
                    highlighted_ranges.iter().map(|(_, r)| *r).collect(),
                    lsp_sender,
                );
            }
            g_beat += 1;
        }

        if let Ok(not) = r.try_recv() {
            match not {
                NotifyEngine::Start => continue,
                NotifyEngine::Stop => {
                    let _ = tui_sender.send(NotifyTUI::Log(Module::SE, "stop playing".to_owned()));
                    return false;
                }
                NotifyEngine::Shutdown => return true,
            }
        }
    }
}

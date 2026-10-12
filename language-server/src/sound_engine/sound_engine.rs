use crate::{
    Module, NotifyTUI, common::{state::SyncState, util::range_convert}, lsp::lsp::NotifyLSP, sound_engine::{
        file_manager::{FileManager, FileManagerCore}, instrument::Instrument, se_diagnostics::{error_diagnostics, play_diagnostics}, semantics::{Value, eval}, value_store::ValueStore,
    },
};
use crossbeam_channel::{Receiver, Sender};
use lsp_types::Uri;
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
    BPM(u64),
    UpdateActiveDoc(Option<Uri>)
}

pub fn spawn_sound_engine(
    state: SyncState,
    bpm: u64,
    lsp_sender: Sender<NotifyLSP>,
    tui_sender: Sender<NotifyTUI>,
) -> (JoinHandle<()>, Sender<NotifyEngine>) {
    let (s, r) = crossbeam_channel::unbounded();

    let handler = thread::spawn(move || {
        let _ = tui_sender.send(NotifyTUI::Log(
            Module::SE,
            "sound engine spawned".to_owned(),
        ));
        let mut bpm = bpm;
        let mut file_manager = Rc::new(RefCell::new(FileManagerCore::new()));
        let value_store = ValueStore::default(&mut file_manager);
        let sink_handle =
            rodio::DeviceSinkBuilder::open_default_sink().expect("open default audio stream");

        loop {
            match r.recv() {
                Ok(NotifyEngine::Start) => {
                    let _ = tui_sender.send(NotifyTUI::Log(Module::SE, "start playing".to_owned()));
                    if play_loop(
                        &state,
                        &mut bpm,
                        &sink_handle,
                        &lsp_sender,
                        &tui_sender,
                        &r,
                        &file_manager,
                        &value_store,
                    ) {
                        let _ =
                            tui_sender.send(NotifyTUI::Log(Module::SE, "shutting down".to_owned()));
                        break;
                    } else {
                        let _ = tui_sender.send(NotifyTUI::StoppedPlaying);
                    }
                }
                Ok(NotifyEngine::Stop) => continue,
                Ok(NotifyEngine::Shutdown) => {
                    let _ = tui_sender.send(NotifyTUI::Log(Module::SE, "shutting down".to_owned()));
                    break;
                }
                Ok(NotifyEngine::BPM(new_bpm)) => {
                    bpm = new_bpm;
                    let _ = tui_sender.send(NotifyTUI::Log(Module::SE, format!("BPM {}", bpm)));
                }
                Ok(NotifyEngine::UpdateActiveDoc(uri)) => {
                    let mut fm = file_manager.borrow_mut();
                    fm.update_active_doc(uri.as_ref());
                    let _ = tui_sender.send(NotifyTUI::Log(Module::SE, format!("file manager relative_to_path {:?}", fm.get_relative_to_path())));
                }
                Err(err) => {
                    let _ = tui_sender.send(NotifyTUI::Log(Module::SE, err.to_string()));
                }
            }
        }
    });

    (handler, s)
}

fn play_loop(
    state: &SyncState,
    bpm: &mut u64,
    sink_handle: &MixerDeviceSink,
    lsp_sender: &Sender<NotifyLSP>,
    tui_sender: &Sender<NotifyTUI>,
    r: &Receiver<NotifyEngine>,
    file_manager: &FileManager,
    value_store: &ValueStore,
) -> bool {
    let (controller, mixer) =
        rodio::mixer::mixer(NonZero::new(2).unwrap(), NonZero::new(44_100).unwrap());
    let player = rodio::Player::connect_new(&sink_handle.mixer());
    let zero_source = Zero::new(NonZero::new(2).unwrap(), NonZero::new(44_100).unwrap());
    controller.add(zero_source);
    player.append(mixer);

    let mut g_beat = 0;
    let mut highlighted_ranges = HashMap::new();
    loop {
        let millis_per_beat = Duration::from_micros((60 * 1_000_002) / *bpm); // BPM 158
        let wait_threshold = millis_per_beat - Duration::from_millis(20);
        let beat_starts = millis_per_beat * g_beat;
        if player.get_pos() + wait_threshold > beat_starts {
            // check if sounds to play
            let state = state.read().unwrap();
            if let Some((uri, doc)) = state.active_doc()
                && let Some(root) = doc.tree.root_node().named_child(0)
            {
                let highlights = match highlighted_ranges.get_mut(uri) {
                    Some(hs) => hs,
                    None => {
                        let hs = vec![];
                        highlighted_ranges.insert(uri.clone(), hs);
                        highlighted_ranges.get_mut(uri).unwrap()
                    }
                };
                // TODO: check if it is well typed as playable first?
                let mut errors = vec![];
                let mut warnings = vec![];
                match eval(root, &doc.body, &g_beat, &value_store, &mut warnings) {
                    Ok(Value::Play(inst, key_hits)) => {
                        for h in key_hits {
                            // schedule sound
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
                                    millis_per_beat * h.duration.get() - (player_pos - beat_starts),
                                ));
                            }
                            highlights.push((g_beat + h.duration.get() - 1, h.document_range));
                        }
                    }
                    Err(err) => {
                        let _ = tui_sender.send(NotifyTUI::Log(Module::SE, format!("{:#}", err)));
                        for (node, msg) in err.iter() {
                            errors.push((node.range(), format! {"Playtime Error: {}", msg}))
                        }
                    }
                    _ => {
                        let _ = tui_sender.send(NotifyTUI::Log(Module::SE, format!("this term can not be played")));
                        error_diagnostics(
                        uri,
                        &vec![(root.range(), "this term can not be played".to_owned())],
                        lsp_sender,
                        )
                    }
                }
                error_diagnostics(uri, &warnings.into_iter().map(|(n, m)| (n.range(), m)).chain(errors).collect(), lsp_sender);
            }

            // highlight played ranges in document
            for (_, highlights) in highlighted_ranges.iter_mut() {
                highlights.sort_unstable_by_key(|(last_beat, _)| *last_beat);
                highlights.reverse();
                while highlights.pop_if(|(lb, _)| *lb < g_beat).is_some() {}
            }
            let player_pos = player.get_pos();
            if player_pos < beat_starts {
                thread::sleep(beat_starts - player_pos)
            };
            for (uri, highlights) in highlighted_ranges.iter_mut() {
                play_diagnostics(
                    &uri,
                    highlights
                        .iter()
                        .filter_map(|(_, r)| range_convert(*r).ok())
                        .collect(),
                    lsp_sender,
                );
            }
            g_beat += 1;
        }

        // only one message per loop? else we can do while
        if let Ok(msg) = r.try_recv() {
            match msg {
                NotifyEngine::Start => continue,
                NotifyEngine::Stop => {
                    let _ = tui_sender.send(NotifyTUI::Log(Module::SE, "stop playing".to_owned()));
                    return false;
                }
                NotifyEngine::Shutdown => return true,
                NotifyEngine::BPM(new_bpm) => {
                    *bpm = new_bpm;
                    let _ = tui_sender.send(NotifyTUI::Log(Module::SE, format!("BPM {}", *bpm)));
                }
                NotifyEngine::UpdateActiveDoc(uri) => {
                    let mut fm = file_manager.borrow_mut();
                    fm.update_active_doc(uri.as_ref());
                    let _ = tui_sender.send(NotifyTUI::Log(Module::SE, format!("file manager relative_to_path {:?}", fm.get_relative_to_path())));
                    return false;
                },
            }
        }
    }
}

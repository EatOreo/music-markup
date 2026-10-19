use crate::{
    Module, NotifyTUI,
    common::state::SyncState,
    lsp::lsp::NotifyLSP,
    sound_engine::{
        file_manager::{FileManager, FileManagerCore},
        se_diagnostics::SeDiagnostics,
        semantics::{Value, eval},
        value_store::ValueStore,
    },
};
use crossbeam_channel::{Receiver, Sender};
use lsp_types::Uri;
use rodio::{MixerDeviceSink, Source, source::Zero};
use std::{
    cell::RefCell,
    num::NonZero,
    rc::Rc,
    sync::Arc,
    thread::{self, JoinHandle},
    time::Duration,
    vec,
};

pub enum NotifyEngine {
    Start,
    Stop,
    Shutdown,
    BPM(u64),
    UpdateActiveDoc(Option<Uri>),
}

pub fn spawn_sound_engine(
    se_receiver: Receiver<NotifyEngine>,
    state: SyncState,
    bpm: u64,
    lsp_sender: Sender<NotifyLSP>,
    tui_sender: Sender<NotifyTUI>,
) -> color_eyre::Result<(JoinHandle<()>, Arc<MixerDeviceSink>)> {
    let sink_handle = match rodio::DeviceSinkBuilder::from_default_device().and_then(|b| {
        b.with_buffer_size(rodio::cpal::BufferSize::Fixed(512))
            .open_stream()
    }) {
        Ok(mut sink_handle) => {
            sink_handle.log_on_drop(false);
            Arc::new(sink_handle)
        }
        Err(err) => {
            let _ = tui_sender.send(NotifyTUI::Log(
                Module::SE,
                format!("ERROR opening default audio stream: {}", err),
            ));
            return Err(err.into());
        }
    };
    let sink = Arc::clone(&sink_handle);
    let handler = thread::spawn(move || {
        let _ = tui_sender.send(NotifyTUI::Log(
            Module::SE,
            "sound engine spawned".to_owned(),
        ));
        let mut bpm = bpm;
        let mut file_manager = Rc::new(RefCell::new(FileManagerCore::new()));
        let value_store = ValueStore::default(&mut file_manager);

        loop {
            match se_receiver.recv() {
                Ok(NotifyEngine::Start) => {
                    let _ = tui_sender.send(NotifyTUI::Log(Module::SE, "start playing".to_owned()));
                    if play_loop(
                        &state,
                        &mut bpm,
                        &sink,
                        &lsp_sender,
                        &tui_sender,
                        &se_receiver,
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
                    let _ = tui_sender.send(NotifyTUI::Log(
                        Module::SE,
                        format!(
                            "file manager relative_to_path {:?}",
                            fm.get_relative_to_path()
                        ),
                    ));
                }
                Err(err) => {
                    let _ = tui_sender.send(NotifyTUI::Log(Module::SE, err.to_string()));
                }
            }
        }
    });
    Ok((handler, sink_handle))
}

fn play_loop(
    state: &SyncState,
    bpm: &mut u64,
    sink_handle: &Arc<MixerDeviceSink>,
    lsp_sender: &Sender<NotifyLSP>,
    tui_sender: &Sender<NotifyTUI>,
    r: &Receiver<NotifyEngine>,
    file_manager: &FileManager,
    value_store: &ValueStore,
) -> bool {
    // unwraps below never panic since Nonzero arguments are constants and not 0
    let (controller, mixer) =
        rodio::mixer::mixer(NonZero::new(2).unwrap(), NonZero::new(44_100).unwrap());
    let player = rodio::Player::connect_new(&sink_handle.mixer());
    let zero_source = Zero::new(NonZero::new(2).unwrap(), NonZero::new(44_100).unwrap());
    controller.add(zero_source);
    player.append(mixer);

    let active_doc_uri = match state.read() {
        Ok(state) => match state.active_doc() {
            Some((uri, _)) => uri.clone(),
            None => {
                let _ = tui_sender.send(NotifyTUI::Log(
                    Module::SE,
                    "tried start playing but no active doc!".to_string(),
                ));
                return false;
            }
        },
        Err(err) => {
            let _ = tui_sender.send(NotifyTUI::Log(
                Module::SE,
                format!(
                    "failed to read synced state at loop start, shutting down sound engine: {}",
                    err
                ),
            ));
            return true;
        }
    };
    let mut g_beat = 0;
    let mut diagnostics = SeDiagnostics::new();
    loop {
        let millis_per_beat = Duration::from_micros((60 * 1_000_002) / *bpm); // BPM 158
        let wait_threshold = millis_per_beat - Duration::from_millis(20);
        let beat_starts = millis_per_beat * g_beat;
        if player.get_pos() + wait_threshold > beat_starts {
            // check if sounds to play
            let state = match state.read() {
                Ok(state) => state,
                Err(err) => {
                    let _ = tui_sender.send(NotifyTUI::Log(
                        Module::SE,
                        format!("failed to read synced state inside loop, shutting down sound engine: {}", err),
                    ));
                    return true;
                }
            };
            if let Some((uri, doc)) = state.active_doc()
                && let Some(root) = doc.tree.root_node().named_child(0)
            {
                if *uri != active_doc_uri {
                    let _ = tui_sender.send(NotifyTUI::Log(
                        Module::SE,
                        "active doc changed during playing, stopping playing".to_string(),
                    ));
                    return false;
                }
                let mut warnings = vec![];
                match eval(root, &doc.body, &g_beat, &value_store, &mut warnings) {
                    Ok(Value::PlaySources(plays)) => {
                        for p in plays {
                            // schedule sound
                            let player_pos = player.get_pos();
                            if player_pos < beat_starts {
                                controller.add(
                                    p.source
                                        .take_duration(millis_per_beat * p.duration.get())
                                        .delay(beat_starts - player_pos),
                                );
                            } else if (player_pos - beat_starts) > millis_per_beat {
                                g_beat += 1;
                                continue;
                            } else {
                                controller.add(p.source.take_duration(
                                    millis_per_beat * p.duration.get() - (player_pos - beat_starts),
                                ));
                            }
                            diagnostics
                                .highlights
                                .push((g_beat + p.duration.get() - 1, p.document_range));
                        }
                        diagnostics.errors.clear();
                    }
                    Err(err) => {
                        diagnostics.errors =
                            err.into_iter().map(|(n, msg)| (n.range(), msg)).collect();
                    }
                    _ => {
                        warnings.push((root, "this term can not be played".to_owned()));
                    }
                }
                diagnostics.warnings = warnings
                    .into_iter()
                    .map(|(n, msg)| (n.range(), msg))
                    .collect();
            }
            diagnostics.log_errors_and_warnings(tui_sender);

            diagnostics.rm_expired_highlights(g_beat);
            let player_pos = player.get_pos();
            if player_pos < beat_starts {
                thread::sleep(beat_starts - player_pos)
            };
            diagnostics.send(active_doc_uri.clone(), lsp_sender);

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
                    let _ = tui_sender.send(NotifyTUI::Log(
                        Module::SE,
                        format!(
                            "file manager relative_to_path {:?}",
                            fm.get_relative_to_path()
                        ),
                    ));
                    return false;
                }
            }
        }
    }
}

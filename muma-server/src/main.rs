use clap::Parser;
use color_eyre::eyre::eyre;
use crossbeam_channel::{Receiver, Sender, select};
use crossterm::event::{KeyCode, KeyEvent, KeyboardEnhancementFlags, PushKeyboardEnhancementFlags};
use crossterm::execute;
use crossterm::terminal::{LeaveAlternateScreen, disable_raw_mode};
use lsp_server::Connection;
use muma_server::common::file_manager::FileManagerCore;
use muma_server::common::state::SyncState;
use muma_server::common::util::bpm_in_uri;
use muma_server::lsp::lsp::spawn_lsp;
use muma_server::sound_engine::instrument::Instrument;
use muma_server::sound_engine::sound_engine::{NotifyEngine, spawn_sound_engine};
use muma_server::tui::tui;
use muma_server::{NotifyTUI, Settings};
use ratatui::DefaultTerminal;
use rodio::{MixerDeviceSink, Player, Source};
use std::collections::HashMap;
use std::io::stdout;
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::Duration;

fn main() -> color_eyre::Result<()> {
    let parse = Settings::parse();
    let mut settings = parse;
    color_eyre::install()?;
    ratatui::run(|t| app(t, &mut settings))?;
    Ok(())
}

fn app(terminal: &mut DefaultTerminal, settings: &mut Settings) -> color_eyre::Result<()> {
    // TODO: not all terminals support this vvv
    execute!(
        stdout(),
        PushKeyboardEnhancementFlags(
            KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
        )
    )?;
    let file_manager = Arc::new(RwLock::new(FileManagerCore::new()));
    let (tui_sender, tui_receiver) = crossbeam_channel::unbounded();
    let (lsp_sender, lsp_receiver) = crossbeam_channel::unbounded();
    let (se_sender, se_receiver) = crossbeam_channel::unbounded();
    let (lsp_connection, _io_thread) = Connection::connect("localhost:8053")?;
    let (_lsp_thread_handler, state) = spawn_lsp(
        lsp_connection,
        lsp_receiver,
        tui_sender.clone(),
        Arc::clone(&file_manager),
    );
    let (_sound_engine_thread_handler, sink_handle) = spawn_sound_engine(
        se_receiver,
        Arc::clone(&state),
        file_manager,
        settings.bpm,
        lsp_sender,
        tui_sender.clone(),
    )?;

    let mut playing = false;
    let mut logs = vec!["TUI: tui started".to_owned()];

    let (key_sender, key_events) = crossbeam_channel::unbounded();
    thread::spawn(move || {
        loop {
            if let Some(key) = crossterm::event::read().ok().and_then(|e| e.as_key_event()) {
                let _ = key_sender.send(key);
            }
        }
    });

    let mut playing_instrument = None;
    loop {
        let _ = main_loop_body(
            &state,
            terminal,
            settings,
            &mut playing,
            &mut logs,
            &key_events,
            &se_sender,
            &tui_receiver,
            &sink_handle,
            &mut playing_instrument,
        )?;
    }
    // _io_thread.join().unwrap();
}

fn main_loop_body(
    state: &SyncState,
    terminal: &mut DefaultTerminal,
    settings: &mut Settings,
    playing: &mut bool,
    logs: &mut Vec<String>,
    key_events: &Receiver<KeyEvent>,
    se_sender: &Sender<NotifyEngine>,
    tui_receiver: &Receiver<NotifyTUI>,
    sink_handle: &Arc<MixerDeviceSink>,
    playing_instrument: &mut Option<(Instrument, HashMap<char, Player>)>,
) -> color_eyre::Result<()> {
    {
        let state = state
            .read()
            .map_err(|e| eyre!("failed to read state 1, shutting down: {}", e))?;
        terminal.draw(|frame| tui::render(frame, &state, *playing, &logs, &settings))?;
    }
    select! {
        recv(key_events) -> key_result => {
            let key = key_result?;
            // TODO: an enum representing ui state
            // hijack key event if we are playing an instrument
            if let Some((inst, players)) = playing_instrument {
                match key.code {
                    KeyCode::Esc => {
                        *playing_instrument = None;
                        logs.push(
                            "stopped playing instrument".to_owned()
                        );
                        return Ok(());
                    }
                    KeyCode::Char(c) if c != ' ' => {
                        if key.is_press() {
                            let player = players
                                .entry(c)
                                .or_insert_with(|| Player::connect_new(sink_handle.mixer()));
                            let src = inst.play_key(&c);
                            player.append(src.take_duration(Duration::from_secs(10)));
                        }
                        // TODO: not all terminals support this vvv
                        if key.is_release() {
                            if let Some(player) = players.get(&c) {
                                player.stop();
                            }
                        }
                        return Ok(());
                    }
                    _ => (),
                }
            }
            if key.is_press() {
                match key.code {
                    KeyCode::Char('q') => {
                        logs.push("TUI: Quitting".to_owned());
                        let _ = se_sender.send(NotifyEngine::Shutdown);
                        // TODO: should we send shutdown to lsp?
                        disable_raw_mode()?;
                        execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
                        terminal.show_cursor()?;
                        std::process::exit(1);
                    }
                    KeyCode::Char(' ') => {
                        *playing = !*playing;
                        if let Err(err) = se_sender.send(if *playing {
                            NotifyEngine::Start
                        } else {
                            NotifyEngine::Stop
                        }) {
                            logs.push(format!("TUI: {}", err))
                        }
                    }
                    KeyCode::Char('k') => {
                        settings.bpm = (settings.bpm + 1).clamp(20, 400);
                        let _ = se_sender.send(NotifyEngine::BPM(settings.bpm));
                    }
                    KeyCode::Char('j') => {
                        settings.bpm = (settings.bpm - 1).clamp(20, 400);
                        let _ = se_sender.send(NotifyEngine::BPM(settings.bpm));
                    }
                    _ => (),
                }
            }
        }
        recv(tui_receiver) -> not_result => {
            let not = not_result?;
            match not {
                NotifyTUI::Log(m, msg) => {
                    let log_msg = format!("{:?}: {}", m, msg);
                    if logs.last().map(|l| *l != log_msg).unwrap_or(true) {
                        logs.push(log_msg)
                    }
                }
                NotifyTUI::OpenedDoc(uri) => {
                    let _ = se_sender.send(NotifyEngine::Stop);
                    let mut s = state
                        .write()
                        .map_err(|e| eyre!("failed to write state 1, shutting down: {}", e))?;
                    s.active_doc_uri = Some(uri);
                    if let Some(ref adu) = s.active_doc_uri {
                        logs.push(format!("TUI: new active doc: {:?}", adu.path()));
                    }
                    if let Some(file_name_bpm) = s.active_doc_uri.as_ref().and_then(bpm_in_uri) {
                        settings.bpm = file_name_bpm.clamp(20, 400);
                        let _ = se_sender.send(NotifyEngine::BPM(settings.bpm));
                    }
                }
                NotifyTUI::ClosedDoc(uri) => {
                    {
                        let s = state
                            .read()
                            .map_err(|e| eyre!("failed to read state 2, shutting down: {}", e))?;
                        if s.active_doc_uri
                            .as_ref()
                            .map(|a| *a != uri)
                            .unwrap_or(false)
                        {
                            return Ok(());
                        }
                    }
                    let _ = se_sender.send(NotifyEngine::Stop);
                    let mut s = state
                        .write()
                        .map_err(|e| eyre!("failed to write state 2, shutting down: {}", e))?;
                    s.active_doc_uri = s.docs.iter().next().map(|(uri, _)| uri.clone());
                    if let Some(ref adu) = s.active_doc_uri {
                        logs.push(format!("TUI: new active doc: {:?}", adu.path()));
                    }
                    if let Some(file_name_bpm) = s.active_doc_uri.as_ref().and_then(bpm_in_uri) {
                        settings.bpm = file_name_bpm.clamp(20, 400);
                        let _ = se_sender.send(NotifyEngine::BPM(settings.bpm));
                    }
                }
                NotifyTUI::StoppedPlaying => *playing = false,
                NotifyTUI::PlayInstrument(inst) => {
                    logs.push("started playing instrument".to_owned());
                    *playing_instrument = Some((inst, HashMap::new()));
                }
            }
        }
        default(Duration::from_millis(100)) => {/* every 100ms render the tui even if no msg received */}
    }
    Ok(())
}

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
use muma_server::lsp::lsp::{NotifyLSP, spawn_lsp};
use muma_server::sound_engine::sound_engine::{NotifyEngine, spawn_sound_engine};
use muma_server::tui::tui::{self, EnteredPane, Pane, TUIState};
use muma_server::{NotifyTUI, Settings};
use ratatui::DefaultTerminal;
use rodio::{MixerDeviceSink, Player, Source};
use std::collections::HashMap;
use std::io::stdout;
use std::sync::{Arc, Mutex};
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
    let file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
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
        lsp_sender.clone(),
        tui_sender,
    )?;

    let mut tui_state = TUIState::Normal(Pane::TOP_LEFT);
    let mut playing = false;
    let mut logs = vec!["TUI: tui started".to_owned()];
    let mut g_beat = 0; // mirror the g_beat of the sound_engine if it chooses to notify the tui about it

    let (key_sender, key_events) = crossbeam_channel::unbounded();
    thread::spawn(move || {
        loop {
            if let Some(key) = crossterm::event::read().ok().and_then(|e| e.as_key_event()) {
                let _ = key_sender.send(key);
            }
        }
    });

    loop {
        let _ = main_loop_body(
            &mut tui_state,
            &state,
            terminal,
            settings,
            &mut playing,
            &mut logs,
            &key_events,
            &se_sender,
            &lsp_sender,
            &tui_receiver,
            &sink_handle,
            &mut g_beat,
        )?;
    }
    // _io_thread.join().unwrap();
}

fn main_loop_body(
    tui_state: &mut TUIState,
    state: &SyncState,
    terminal: &mut DefaultTerminal,
    settings: &mut Settings,
    playing: &mut bool,
    logs: &mut Vec<String>,
    key_events: &Receiver<KeyEvent>,
    se_sender: &Sender<NotifyEngine>,
    lsp_sender: &Sender<NotifyLSP>,
    tui_receiver: &Receiver<NotifyTUI>,
    sink_handle: &Arc<MixerDeviceSink>,
    g_beat: &mut u32,
) -> color_eyre::Result<()> {
    {
        let state = state
            .read()
            .map_err(|e| eyre!("failed to read state 1, shutting down: {}", e))?;
        terminal.draw(|frame| {
            tui::render(
                frame, &tui_state, &state, *playing, &logs, &settings, g_beat,
            )
        })?;
    }
    select! {
        recv(key_events) -> key_result => {
            let key = key_result?;
            match tui_state {
                TUIState::Normal(pane) => {
                    if key.is_press() {
                        match (*pane, key.code) {
                            (Pane::RIGHT, KeyCode::Char('h')) => *pane = Pane::TOP_LEFT,
                            (Pane::TOP_LEFT, KeyCode::Char('l')) => *pane = Pane::RIGHT,
                            (Pane::TOP_LEFT, KeyCode::Char('j')) => *pane = Pane::BOTTOM_LEFT,
                            (Pane::BOTTOM_LEFT, KeyCode::Char('l')) => *pane = Pane::RIGHT,
                            (Pane::BOTTOM_LEFT, KeyCode::Char('k')) => *pane = Pane::TOP_LEFT,
                            (Pane::ActiveDoc, KeyCode::Char('s')) => 
                                if let Ok(state) = state.read() && let Some((uri, _)) = state.active_doc() {
                                    let _ = lsp_sender.send(NotifyLSP::OpenDocument(uri.clone()));
                                }
                            _ => ()
                        }
                        if key.code.is_enter() && let Some(entered) = pane.enter_into() {
                            *tui_state = TUIState::Entered(entered);
                        }
                    }
                },
                TUIState::Entered(entered) => {
                    if key.code.is_esc() {
                        *tui_state = TUIState::Normal(Pane::TOP_LEFT);
                        return Ok(());
                    }
                    match entered {
                        EnteredPane::PlayingInstrument(inst, players) =>  {
                            if let KeyCode::Char(c) = key.code && c != ' ' {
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
                        }
                        EnteredPane::Bpm => {
                            if key.is_release() {return Ok(())}
                            if key.code.is_char('k') {
                                settings.bpm += 1;
                                let _ = se_sender.send(NotifyEngine::BPM(settings.bpm));
                            }
                            if key.code.is_char('j') {
                                settings.bpm -= 1;
                                let _ = se_sender.send(NotifyEngine::BPM(settings.bpm));
                            }
                        },
                    }
                },
            }
            if key.code == KeyCode::Char('q') {
                logs.push("TUI: Quitting".to_owned());
                let _ = se_sender.send(NotifyEngine::Shutdown);
                // TODO: should we send shutdown to lsp?
                disable_raw_mode()?;
                execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
                terminal.show_cursor()?;
                std::process::exit(1);
            }
            if key.code == KeyCode::Char(' ') && key.is_press() {
                *playing = !*playing;
                if let Err(err) = se_sender.send(if *playing {
                    NotifyEngine::Start
                } else {
                    NotifyEngine::Stop
                }) {
                    logs.push(format!("TUI: {}", err))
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
                    logs.push("TUI: loaded playing instrument".to_owned());
                    *tui_state = TUIState::Entered(EnteredPane::PlayingInstrument(inst, HashMap::new()));
                }
                NotifyTUI::GBeat(beat) => *g_beat = beat,
            }
        }
        default(Duration::from_millis(100)) => {/* every 100ms render the tui even if no msg received */}
    }
    Ok(())
}

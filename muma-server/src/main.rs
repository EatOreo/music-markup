use clap::Parser;
use color_eyre::eyre::eyre;
use crossbeam_channel::{Receiver, Sender};
use crossterm::event::KeyCode;
use crossterm::execute;
use crossterm::terminal::{LeaveAlternateScreen, disable_raw_mode};
use lsp_server::Connection;
use muma_server::common::state::SyncState;
use muma_server::common::util::bpm_in_uri;
use muma_server::lsp::lsp::spawn_lsp;
use muma_server::sound_engine::sound_engine::{NotifyEngine, spawn_sound_engine};
use muma_server::tui::tui;
use muma_server::{NotifyTUI, Settings};
use ratatui::DefaultTerminal;
use std::sync::Arc;
use std::time::Duration;

fn main() -> color_eyre::Result<()> {
    let mut settings = Settings::parse();
    color_eyre::install()?;
    ratatui::run(|t| app(t, &mut settings))?;
    Ok(())
}

fn app(terminal: &mut DefaultTerminal, settings: &mut Settings) -> color_eyre::Result<()> {
    let (tui_sender, tui_receiver) = crossbeam_channel::unbounded();
    let (lsp_sender, lsp_receiver) = crossbeam_channel::unbounded();
    let (se_sender, se_receiver) = crossbeam_channel::unbounded();
    let (lsp_connection, _io_thread) = Connection::connect("localhost:8053")?;
    let (_lsp_thread_handler, state) = spawn_lsp(lsp_connection, lsp_receiver, tui_sender.clone());
    let _sound_engine_thread_handler = spawn_sound_engine(
        se_receiver,
        Arc::clone(&state),
        settings.bpm,
        lsp_sender,
        tui_sender,
    );

    let mut playing = false;
    let mut logs = vec!["TUI: tui started".to_owned()];

    let _ = terminal.clear();
    loop {
        let _ = main_loop_body(
            &state,
            terminal,
            settings,
            &mut playing,
            &mut logs,
            &se_sender,
            &tui_receiver,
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
    se_sender: &Sender<NotifyEngine>,
    tui_receiver: &Receiver<NotifyTUI>,
) -> color_eyre::Result<()> {
    {
        let state = state
            .read()
            .map_err(|e| eyre!("failed to read state 1, shutting down: {}", e))?;
        terminal.draw(|frame| tui::render(frame, &state, *playing, &logs, &settings))?;
    }

    if crossterm::event::poll(Duration::from_millis(100))?
        && let Some(key) = crossterm::event::read()?.as_key_press_event()
    {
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
    while let Ok(not) = tui_receiver.try_recv() {
        match not {
            NotifyTUI::Log(m, msg) => {
                let log_msg = format!("{:?}: {}", m, msg);
                if logs.last().map(|l| *l != log_msg).unwrap_or(true) {
                    logs.push(log_msg)
                }
            }
            NotifyTUI::OpenedDoc(uri) => {
                let mut s = state
                    .write()
                    .map_err(|e| eyre!("failed to write state 1, shutting down: {}", e))?;
                s.active_doc_uri = Some(uri);
                let _ = se_sender.send(NotifyEngine::UpdateActiveDoc(s.active_doc_uri.clone()));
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
                        continue;
                    }
                }
                let mut s = state
                    .write()
                    .map_err(|e| eyre!("failed to write state 2, shutting down: {}", e))?;
                s.active_doc_uri = s.docs.iter().next().map(|(uri, _)| uri.clone());
                let _ = se_sender.send(NotifyEngine::UpdateActiveDoc(s.active_doc_uri.clone()));
                if let Some(ref adu) = s.active_doc_uri {
                    logs.push(format!("TUI: new active doc: {:?}", adu.path()));
                }
                if let Some(file_name_bpm) = s.active_doc_uri.as_ref().and_then(bpm_in_uri) {
                    settings.bpm = file_name_bpm.clamp(20, 400);
                    let _ = se_sender.send(NotifyEngine::BPM(settings.bpm));
                }
            }
            NotifyTUI::StoppedPlaying => *playing = false,
        }
    }
    Ok(())
}

use clap::Parser;
use crossterm::event::KeyCode;
use crossterm::execute;
use crossterm::terminal::{LeaveAlternateScreen, disable_raw_mode};
use language_server::NotifyTUI;
use language_server::common::state::ServerState;
use language_server::common::util::bpm_in_uri;
use language_server::lsp::lsp::spawn_lsp;
use language_server::sound_engine::sound_engine::{NotifyEngine, spawn_sound_engine};
use lsp_server::Connection;
use ratatui::layout::{Constraint, Layout, Rect, Spacing};
use ratatui::style::Color;
use ratatui::symbols::merge::MergeStrategy;
use ratatui::widgets::{Block, List, ListState, Paragraph, Wrap};
use ratatui::{DefaultTerminal, Frame};
use std::sync::Arc;
use std::time::Duration;

#[derive(Parser, Debug)]
#[command(version = "0.1.0", about = "muke music markup language")]
struct Settings {
    #[arg(long, default_value_t = 158, value_parser = clap::value_parser!(u64).range(20..=400))]
    bpm: u64,
}

fn main() -> color_eyre::Result<()> {
    let mut settings = Settings::parse();
    color_eyre::install()?;
    ratatui::run(|t| app(t, &mut settings))?;
    Ok(())
}

fn app(terminal: &mut DefaultTerminal, settings: &mut Settings) -> std::io::Result<()> {
    let (s, r) = crossbeam_channel::unbounded();
    let (lsp_connection, _io_thread) = Connection::connect("localhost:8053")?;
    let (_lsp_thread_handler, state, lsp_sender) = spawn_lsp(lsp_connection, s.clone()).unwrap();
    let (_sound_engine_thread_handler, se_sender) =
        spawn_sound_engine(Arc::clone(&state), settings.bpm, lsp_sender, s);

    let mut playing = false;
    let mut logs = vec!["TUI: tui started".to_owned()];

    let _ = terminal.clear();
    loop {
        {
            let state = state.read().unwrap();
            terminal.draw(|frame| render(frame, &state, playing, &logs, &settings))?;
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
                    playing = !playing;
                    if let Err(err) = se_sender.send(if playing {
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
        while let Ok(not) = r.try_recv() {
            match not {
                NotifyTUI::Log(m, msg) => logs.push(format!("{:?}: {}", m, msg)),
                NotifyTUI::OpenedDoc(uri) => {
                    let mut s = state.write().unwrap();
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
                        let s = state.read().unwrap();
                        if s.active_doc_uri
                            .as_ref()
                            .map(|a| *a != uri)
                            .unwrap_or(false)
                        {
                            continue;
                        }
                    }
                    let mut s = state.write().unwrap();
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
                NotifyTUI::StoppedPlaying => playing = false,
            }
        }
    }
    // _io_thread.join().unwrap();
}

fn render(
    frame: &mut Frame,
    state: &ServerState,
    playing: bool,
    logs: &Vec<String>,
    settings: &Settings,
) {
    let [left, right] = Layout::horizontal([Constraint::Fill(1); 2])
        .spacing(Spacing::Overlap(1))
        .areas(frame.area());
    let [top_right, bottom_right] = Layout::vertical([Constraint::Fill(1); 2])
        .spacing(Spacing::Overlap(1))
        .areas(right);

    let left_block = Block::bordered()
        .title(if playing { "playing" } else { "paused" })
        .merge_borders(MergeStrategy::Exact);
    {
        let t = match state.active_doc() {
            Some((_, doc)) => doc.tree.root_node().to_sexp(),
            None => "no mukes".to_owned(),
        };
        let p = Paragraph::new(t).wrap(Wrap { trim: true });
        frame.render_widget(p, left_block.inner(left));
    }
    frame.render_widget(left_block, left);

    let top_right_block = Block::bordered()
        .title("BPM")
        .merge_borders(MergeStrategy::Exact);
    {
        frame.render_widget(
            format!("{}", settings.bpm),
            top_right_block.inner(top_right),
        );
    }
    frame.render_widget(top_right_block, top_right);

    let bottom_right_block = Block::bordered()
        .title("logs")
        .merge_borders(MergeStrategy::Exact);
    {
        render_logs(frame, bottom_right_block.inner(bottom_right), logs);
    }
    frame.render_widget(bottom_right_block, bottom_right);
}

pub fn render_logs(frame: &mut Frame, area: Rect, logs: &Vec<String>) {
    let list = List::new(logs.iter().map(String::as_str)).style(Color::White);

    let mut list_state = ListState::default();
    list_state.select_last();
    frame.render_stateful_widget(list, area, &mut list_state);
}

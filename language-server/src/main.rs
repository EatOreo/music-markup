mod language;
mod lsp;
mod shared;
mod sound_engine;

use crate::lsp::lsp::spawn_language_server;
use crate::shared::state::ServerState;
use crate::sound_engine::sound_engine::{NotifyEngine, spawn_sound_engine};
use crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect, Spacing};
use ratatui::style::Color;
use ratatui::symbols::merge::MergeStrategy;
use ratatui::widgets::{Block, List, ListState, Paragraph, Wrap};
use ratatui::{DefaultTerminal, Frame};
use std::sync::Arc;
use std::time::Duration;

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    ratatui::run(app)?;
    Ok(())
}

pub enum NotifyTUI {
    Log(Module, String),
}
#[derive(Debug)]
pub enum Module {
    TUI,
    SE,
    LSP,
}

fn app(terminal: &mut DefaultTerminal) -> std::io::Result<()> {
    let (s, r) = crossbeam_channel::unbounded();
    let (_lsp_thread_handler, state, lsp_sender) = spawn_language_server(s.clone()).unwrap();
    let (_sound_engine_thread_handler, se_sender) =
        spawn_sound_engine(Arc::clone(&state), lsp_sender, s);

    let mut playing = false;
    let mut logs = vec!["TUI: tui started".to_owned()];

    let _ = terminal.clear();
    loop {
        {
            let state = state.read().unwrap();
            terminal.draw(|frame| render(frame, &state, playing, &logs))?;
        }

        if crossterm::event::poll(Duration::from_millis(100))?
            && let Some(key) = crossterm::event::read()?.as_key_press_event()
        {
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => {
                    logs.push("TUI: Quitting".to_owned());
                    let _ = se_sender.send(NotifyEngine::Shutdown);
                    // TODO: should we send shutdown to lsp?
                    let _ = terminal.clear();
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
                _ => (),
            }
        }
        if let Ok(not) = r.try_recv() {
            match not {
                NotifyTUI::Log(m, msg) => logs.push(format!("{:?}: {}", m, msg)),
            }
        }
    }
}

fn render(frame: &mut Frame, state: &ServerState, playing: bool, logs: &Vec<String>) {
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
        .title("BPM?")
        .merge_borders(MergeStrategy::Exact);
    {}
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

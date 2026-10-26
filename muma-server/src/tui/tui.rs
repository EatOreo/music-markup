use std::collections::HashMap;

use crate::Settings;
use crate::common::state::ServerState;
use crate::sound_engine::instrument::Instrument;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect, Spacing};
use ratatui::style::{Color, Style};
use ratatui::symbols::merge::MergeStrategy;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, List, ListState, Paragraph, Wrap};
use strum::{EnumIter, IntoEnumIterator};

pub enum TUIState {
    Standard(Pane),
    Entered(EnteredPane),
}

#[derive(EnumIter, PartialEq, Clone, Copy)]
pub enum Pane {
    Logs,
    Tree,
    Bpm,
}
impl Pane {
    pub const RIGHT: Pane = Pane::Logs;
    pub const TOP_LEFT: Pane = Pane::Tree;
    pub const BOTTOM_LEFT: Pane = Pane::Bpm;

    pub fn enter_into(&self) -> Option<EnteredPane> {
        match self {
            Pane::Logs => None,
            Pane::Tree => None,
            Pane::Bpm => Some(EnteredPane::Bpm),
        }
    }
    pub fn title(&self) -> &'static str {
        match self {
            Pane::Logs => "logs",
            Pane::Tree => "tree",
            Pane::Bpm => "BPM",
        }
    }
}

pub enum EnteredPane {
    PlayingInstrument(Instrument, HashMap<char, rodio::Player>),
    Bpm,
}
impl EnteredPane {
    pub fn title(&self) -> &'static str {
        match self {
            EnteredPane::PlayingInstrument(_, _) => "playing instrument",
            EnteredPane::Bpm => "BPM",
        }
    }
}

pub fn render(
    frame: &mut Frame,
    tui_state: &TUIState,
    server_state: &ServerState,
    playing: bool,
    logs: &Vec<String>,
    _settings: &Settings,
) {
    let [center, footer] =
        Layout::vertical([Constraint::Percentage(100), Constraint::Min(1)]).areas(frame.area());

    match tui_state {
        TUIState::Standard(selected_pane) => {
            let [left, right] = Layout::horizontal([Constraint::Fill(1); 2])
                .spacing(Spacing::Overlap(1))
                .areas(center);
            let [top_left, bottom_left] =
                Layout::vertical([Constraint::Fill(3), Constraint::Fill(1)])
                    .spacing(Spacing::Overlap(1))
                    .areas(left);
            for pane in Pane::iter() {
                let mut area = match pane {
                    Pane::RIGHT => right,
                    Pane::TOP_LEFT => top_left,
                    Pane::BOTTOM_LEFT => bottom_left,
                };
                let mut block = Block::bordered()
                    .merge_borders(MergeStrategy::Exact)
                    .title(pane.title());
                if pane == *selected_pane {
                    block = block.border_style(Color::Yellow);
                }
                frame.render_widget(&block, area);
                area = block.inner(area);
                // render contents
                match Pane::from(pane) {
                    Pane::Logs => render_logs(frame, area, logs),
                    Pane::Tree => frame.render_widget(
                        Paragraph::new(match server_state.active_doc() {
                            Some((_, doc)) => doc.tree.root_node().to_sexp(),
                            None => "no active music-markup (.muma) document".to_owned(),
                        })
                        .wrap(Wrap { trim: true }),
                        area,
                    ),
                    Pane::Bpm => frame.render_widget(format!("{}", _settings.bpm), area),
                }
            }
        }
        TUIState::Entered(entered) => {
            let entered_area = {
                let [left, right] = Layout::horizontal([Constraint::Fill(2), Constraint::Fill(1)])
                    .spacing(Spacing::Overlap(1))
                    .areas(center);
                let logs_block = Block::bordered()
                    .merge_borders(MergeStrategy::Exact)
                    .title(Pane::Logs.title());
                render_logs(frame, logs_block.inner(right), logs);
                frame.render_widget(logs_block, right);

                let entered_block = Block::bordered()
                    .title(entered.title())
                    .merge_borders(MergeStrategy::Exact)
                    .border_type(BorderType::Thick)
                    .border_style(Color::Yellow);
                frame.render_widget(&entered_block, left);
                entered_block.inner(left)
            };
            match entered {
                EnteredPane::PlayingInstrument(_, _) => {
                    frame.render_widget("Playing instrument", entered_area);
                }
                EnteredPane::Bpm => frame.render_widget(format!("{}", _settings.bpm), entered_area),
            }
        }
    }

    let mut footer_contents = vec![
        Span::raw("space: "),
        if playing {
            Span::styled("Stop Playing", Style::default().fg(Color::Red))
        } else {
            Span::styled("Start Playing", Style::default().fg(Color::Green))
        },
    ];
    match tui_state {
        TUIState::Standard(pane) => {
            footer_contents.insert(0, Span::raw("q: Quit  "));
            footer_contents.push(Span::raw("  hjkl: Move Pane"));
            if pane.enter_into().is_some() {
                footer_contents.push(Span::raw("  Enter: Enter into Pane"));
            }
        }
        TUIState::Entered(entered) => {
            footer_contents.insert(0, Span::raw("Esc: Exit Pane  "));
            match entered {
                EnteredPane::PlayingInstrument(_, _) => {
                    footer_contents.push(Span::raw("  [0-9a-z]: Play Instrument"))
                }
                EnteredPane::Bpm => {
                    footer_contents.push(Span::raw("  k: +1"));
                    footer_contents.push(Span::raw("  j: -1"));
                }
            }
        }
    }

    let footer_block = Block::new();
    {
        frame.render_widget(Line::from(footer_contents), footer_block.inner(footer));
    }
    frame.render_widget(footer_block, footer);
}

pub fn render_logs(frame: &mut Frame, area: Rect, logs: &Vec<String>) {
    let list = List::new(
        logs.iter()
            .flat_map(|l| {
                textwrap::wrap(
                    l,
                    textwrap::Options::new(area.width as usize).subsequent_indent("  "),
                )
                .into_iter()
            })
            .map(Line::from),
    )
    .style(Color::White);

    let mut list_state = ListState::default();
    list_state.select_last();
    frame.render_stateful_widget(list, area, &mut list_state);
}

use crate::{
    Settings,
    common::state::ServerState,
    sound_engine::instrument::Instrument,
    tui::{
        active_doc_pane::render_active_doc, logs_pane::render_logs,
        playing_instrument_pane::render_playing_instrument_entered,
    },
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout},
    style::{Color, Style},
    symbols::merge::MergeStrategy,
    text::{Line, Span},
    widgets::{Block, BorderType},
};
use std::collections::HashMap;
use strum::{EnumIter, IntoEnumIterator};

pub enum TUIState {
    Normal(Pane),
    Entered(EnteredPane),
}

#[derive(EnumIter, PartialEq, Clone, Copy)]
pub enum Pane {
    Logs,
    ActiveDoc,
    Bpm,
}
impl Pane {
    pub const RIGHT: Pane = Pane::Logs;
    pub const TOP_LEFT: Pane = Pane::ActiveDoc;
    pub const BOTTOM_LEFT: Pane = Pane::Bpm;

    pub fn enter_into(&self) -> Option<EnteredPane> {
        match self {
            Pane::Logs => None,
            Pane::ActiveDoc => None,
            Pane::Bpm => Some(EnteredPane::Bpm),
        }
    }
    pub fn title(&self) -> &'static str {
        match self {
            Pane::Logs => "logs",
            Pane::ActiveDoc => "active doc",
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
            EnteredPane::PlayingInstrument(_, _) => "Playing Instrument",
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
    g_beat: &u32,
) {
    let [center, footer] =
        Layout::vertical([Constraint::Percentage(100), Constraint::Min(1)]).areas(frame.area());

    match tui_state {
        TUIState::Normal(selected_pane) => {
            let [left, right] = Layout::horizontal([Constraint::Fill(1); 2]).areas(center);
            let [top_left, bottom_left] =
                Layout::vertical([Constraint::Fill(5), Constraint::Fill(2)]).areas(left);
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
                    block = block.border_style(Color::LightBlue);
                }
                frame.render_widget(&block, area);
                area = block.inner(area);
                // render contents
                match Pane::from(pane) {
                    Pane::Logs => render_logs(frame, area, logs),
                    Pane::ActiveDoc => render_active_doc(frame, area, server_state, &g_beat),
                    Pane::Bpm => frame.render_widget(format!("{}", _settings.bpm), area),
                }
            }
        }
        TUIState::Entered(entered) => {
            let entered_area = {
                let [left, right] =
                    Layout::horizontal([Constraint::Fill(2), Constraint::Fill(1)]).areas(center);
                let logs_block = Block::bordered()
                    .merge_borders(MergeStrategy::Exact)
                    .title(Pane::Logs.title())
                    .border_style(Color::DarkGray);
                render_logs(frame, logs_block.inner(right), logs);
                frame.render_widget(logs_block, right);

                let entered_block = Block::bordered()
                    .merge_borders(MergeStrategy::Exact)
                    .title(entered.title())
                    .border_type(BorderType::Thick)
                    .border_style(Color::LightBlue);
                frame.render_widget(&entered_block, left);
                entered_block.inner(left)
            };
            match entered {
                EnteredPane::PlayingInstrument(inst, players) => {
                    render_playing_instrument_entered(frame, entered_area, &inst, &players)
                }
                EnteredPane::Bpm => frame.render_widget(format!("{}", _settings.bpm), entered_area),
            }
        }
    }

    let mut footer_contents = vec![
        if playing {
            Span::styled("Stop Playing", Style::default().fg(Color::Red))
        } else {
            Span::styled("Start Playing", Style::default().fg(Color::Green))
        },
        Span::raw(": <space>"),
    ];
    match tui_state {
        TUIState::Normal(pane) => {
            footer_contents.insert(0, Span::raw("Quit: q | "));
            footer_contents.push(Span::raw(" | move pane: hjkl"));
            if pane.enter_into().is_some() {
                footer_contents.push(Span::raw(" | into pane: <enter>"));
            }
            // extra shortcut keys
            match pane {
                Pane::ActiveDoc => {
                    footer_contents.push(Span::raw(" | show doc: s"));
                },
                Pane::Logs => (),
                Pane::Bpm => (),
            }
        }
        TUIState::Entered(entered) => {
            footer_contents.insert(0, Span::raw("Exit pane: <esc> | "));
            match entered {
                EnteredPane::PlayingInstrument(_, _) => {
                    footer_contents.push(Span::raw(" | Play Instrument: [0-9a-z]"))
                }
                EnteredPane::Bpm => {
                    footer_contents.push(Span::raw(" | +1/-1: k/j"));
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

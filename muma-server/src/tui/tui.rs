use crate::Settings;
use crate::common::state::ServerState;
use crate::sound_engine::instrument::Instrument;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect, Spacing};
use ratatui::style::{Color, Style};
use ratatui::symbols::merge::MergeStrategy;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, List, ListState, Paragraph, Wrap};
use std::collections::HashMap;

pub enum TUIState {
    Standard(StandardTUI),
    PlayingInstrument(Instrument, HashMap<char, rodio::Player>),
}

#[derive(Eq, Hash, PartialEq)]
pub enum StandardTUI {
    TopLeft,
    BottomLeft,
}

pub fn render(
    frame: &mut Frame,
    tui_state: &TUIState,
    server_state: &ServerState,
    playing: bool,
    logs: &Vec<String>,
    settings: &Settings,
) {
    let [center, footer] =
        Layout::vertical([Constraint::Percentage(100), Constraint::Min(1)]).areas(frame.area());
    let [left, right] = Layout::horizontal([Constraint::Fill(1); 2])
        .spacing(Spacing::Overlap(1))
        .areas(center);
    let [top_left, bottom_left] = Layout::vertical([Constraint::Fill(1); 2])
        .spacing(Spacing::Overlap(1))
        .areas(left);

    

    let right_block = Block::bordered()
        .title("logs")
        .merge_borders(MergeStrategy::Exact);
    {
        render_logs(frame, right_block.inner(right), logs);
    }
    frame.render_widget(right_block, right);

    let footer_contents = match tui_state {
        TUIState::Standard(standard_tui) => {
            let mut panes = HashMap::new();
            panes.insert(
                StandardTUI::TopLeft,
                (
                    top_left,
                    (match server_state.active_doc() {
                        Some((_, doc)) => doc.tree.root_node().to_sexp(),
                        None => "no active music-markup (.muma) document".to_owned(),
                    }),
                    "tree"
                ),
            );
            panes.insert(
                StandardTUI::BottomLeft,
                (bottom_left, format!("{}", settings.bpm), "BPM"),
            );

            let selected = panes.remove(standard_tui);

            for (pane, (area, content, title)) in panes {
                if pane != *standard_tui {
                    let block = Block::bordered()
                        .merge_borders(MergeStrategy::Exact)
                        .title(title);
                    frame.render_widget(
                        Paragraph::new(content).wrap(Wrap { trim: true }),
                        block.inner(area),
                    );
                    frame.render_widget(block, area);
                }
            }

            if let Some((area, content, title)) = selected {
                let block = Block::bordered()
                    .merge_borders(MergeStrategy::Exact)
                    .border_type(BorderType::Thick)
                    .border_style(Color::Yellow)
                    .title(title);
                frame.render_widget(
                    Paragraph::new(content).wrap(Wrap { trim: true }),
                    block.inner(area),
                );
                frame.render_widget(block, area);
            }
            Line::from(vec![
                Span::raw("q: Quit  "),
                Span::raw("[space]: "),
                if playing {
                    Span::styled("Stop Playing", Style::default().fg(Color::Red))
                } else {
                    Span::styled("Start Playing", Style::default().fg(Color::Green))
                },
                Span::raw("  hjkl: Move Pane"),
            ])
        }
        TUIState::PlayingInstrument(_, _) => {
            let left_block = Block::bordered()
                .merge_borders(MergeStrategy::Exact)
                .border_type(BorderType::Thick)
                .border_style(Color::Yellow);
            frame.render_widget("Playing Instrument", left_block.inner(left));
            frame.render_widget(left_block, left);

            Line::from(vec![
                Span::raw("[Esc]: Exit Instrument  "),
                Span::raw("[space]: "),
                if playing {
                    Span::styled("Stop Playing", Style::default().fg(Color::Red))
                } else {
                    Span::styled("Start Playing", Style::default().fg(Color::Green))
                },
                Span::raw("  [0-9a-z]: Intrument Keys"),
            ])
        }
    };
    let footer_block = Block::new();
    {
        frame.render_widget(footer_contents, footer_block.inner(footer));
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

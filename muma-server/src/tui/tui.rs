use crate::Settings;
use crate::common::state::ServerState;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect, Spacing};
use ratatui::style::Color;
use ratatui::symbols::merge::MergeStrategy;
use ratatui::text::Line;
use ratatui::widgets::{Block, List, ListState, Paragraph, Wrap};

pub fn render(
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
            None => "no active music-markup (.muma) document".to_owned(),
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

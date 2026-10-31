use ratatui::{Frame, layout::Rect, style::Color, text::Line, widgets::{List, ListState}};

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
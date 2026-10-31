use crate::common::state::ServerState;
use ratatui::{Frame, layout::Rect, widgets::{Paragraph, Wrap}};

pub fn render_active_doc(frame: &mut Frame, area: Rect, server_state: &ServerState) {
    frame.render_widget(
        Paragraph::new(match server_state.active_doc() {
            Some((_, doc)) => doc.tree.root_node().to_sexp(),
            None => "no active music-markup (.muma) document".to_owned(),
        })
        .wrap(Wrap { trim: true }),
        area,
    )
}

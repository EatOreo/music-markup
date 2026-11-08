use crate::{common::state::ServerState, language::type_system::Type};
use ratatui::{
    Frame, layout::Rect, style::{Color, Style, Stylize}, text::{Line, Span}, widgets::{Paragraph, Wrap},
};

pub fn render_active_doc(frame: &mut Frame, area: Rect, server_state: &ServerState, g_beat: &u32) {
    let mut lines = vec![];

    match server_state.active_doc() {
        Some((uri, doc)) => {
            if let Ok(path) = uri.to_file_path()
                && let Some(file) = path.file_name()
            {
                lines.push(
                    Line::from(format!("{}", file.to_string_lossy())).style(Style::new().bold()),
                );
            }
            if let Some(Type::Playable(sig, len)) = doc.type_cache
            {
                lines.push(Line::from(format!("{}", sig)).style(Style::new().bold()));
                let bar_at = *g_beat / sig.0;
                let mut spans = vec![Span::raw("[")];
                for i in 0..len.get().min(1000) {
                    if i == bar_at {
                        spans.push(Span::raw(" ").bg(Color::Blue));
                    } else {
                        spans.push(Span::raw(" "));
                    }
                    if i == len.get() - 1 {
                        spans.push(Span::raw("]"));
                    } else {
                        spans.push(Span::raw("|"));
                    }
                }
                // spans.push(Span::raw(format!(" {}/{}", g_beat, sig.0 * len)));
                lines.push(Line::from(spans));
            }
            lines.push(Line::default());
            lines.push(Line::from(doc.tree.root_node().to_sexp()));
        }
        None => lines.push(Line::from(
            "no active music-markup (.muma) document".to_owned(),
        )),
    };

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), area)
}

use std::collections::HashMap;

use ratatui::{
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use rodio::Player;

use crate::sound_engine::instrument::Instrument;

pub fn render_playing_instrument_entered(
    frame: &mut Frame,
    area: Rect,
    inst: &Instrument,
    players: &HashMap<char, Player>,
) {
    let mut lines = vec![];

    let mut spans = vec![];
    let numbers = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'];
    for key in numbers {
        render_key(inst, players, &mut spans, key);
    }
    lines.push(Line::from(spans));
    let mut spans = vec![];
    spans.push(Span::raw(" "));
    let qwerty = ['q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p'];
    for key in qwerty {
        render_key(inst, players, &mut spans, key);
    }
    lines.push(Line::from(spans));
    let mut spans = vec![];
    spans.push(Span::raw("\n  "));
    let asdf = ['a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l'];
    for key in asdf {
        render_key(inst, players, &mut spans, key);
    }
    lines.push(Line::from(spans));
    let mut spans = vec![];
    spans.push(Span::raw("\n   "));
    let zxcv = ['z', 'x', 'c', 'v', 'b', 'n', 'm'];
    for key in zxcv {
        render_key(inst, players, &mut spans, key);
    }
    lines.push(Line::from(spans));
    frame.render_widget(Paragraph::new(lines), area);
}

fn render_key(
    inst: &Instrument,
    players: &HashMap<char, Player>,
    spans: &mut Vec<Span<'_>>,
    key: char,
) {
    let text = format!("{} ", key);
    let span = if players.get(&key).map(|p| !p.empty()).unwrap_or(false) {
        Span::styled(text, Style::default().fg(if inst.has_key(&key) {Color::Green} else {Color::Red}))
    } else {
        if inst.has_key(&key) {
            Span::raw(text)
        } else {
            Span::raw("  ")
        }
    };
    spans.push(span);
}

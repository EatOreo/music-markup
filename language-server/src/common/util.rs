use anyhow::Result;
use crossbeam_channel::Sender;
use lsp_server::Message;
use lsp_types::{LogMessageNotification, LogMessageParams, Notification, Position, Range, Uri};
use tree_sitter::{Node, Point};

pub fn log_info(sender: &Sender<Message>, msg: String) -> Result<()> {
    sender.send(Message::Notification(lsp_server::Notification::new(
        LogMessageNotification::METHOD.into(),
        LogMessageParams {
            kind: lsp_types::MessageType::Info,
            message: msg,
        },
    )))?;
    Ok(())
}

pub fn point_to_position(point: Point) -> Result<Position> {
    Ok(Position::new(
        point.row.try_into()?,
        point.column.try_into()?,
    ))
}

pub fn position_to_point(position: Position) -> Result<Point> {
    Ok(Point::new(
        position.line.try_into()?,
        position.character.try_into()?,
    ))
}

pub fn range_convert<'a>(range: tree_sitter::Range) -> Result<Range> {
    Ok(Range::new(
        point_to_position(range.start_point)?,
        point_to_position(range.end_point)?,
    ))
}

pub fn range_of_node<'a>(node: Node<'a>) -> Result<Range> {
    range_convert(node.range())
}

// ignores digits if more than 3
pub fn bpm_in_uri(uri: &Uri) -> Option<u64> {
    let path = uri.path();
    if path.ends_with("bpm.muke") {
        let mut bpm_suffix = &path[path.len() - 11..path.len() - 8];
        while bpm_suffix.len() > 0 {
            if let Ok(bpm) = bpm_suffix.parse::<u64>() && bpm > 0 {
                return Some(bpm);
            }
            bpm_suffix = &bpm_suffix[1..];
        }
    }
    None
}

#[test]
fn bpm_in_uri_test() {
    let cases = vec![
        ("/tmp/bob_134bpm.muke", Some(134)),
        ("/tmp/x_1bpm.muke", Some(1)),
        ("/tmp/123213_91bpm.muke", Some(91)),
        ("/tmp/123213bpm.muke", Some(213)),
        ("/tmp/1xbpm.muke", None),
        ("/tmp/100bpm.muke", Some(100)),
        ("/tmp/10bpm.muke", Some(10)),
        ("/tmp/music_10bpm.muk", None),
        ("/tmp/music_10.muk", None),
        ("/tmp/music10bpm.muke", Some(10)),
        ("/tmp/music1.muke", None),
        ("/tmp/bob_-34bpm.muke", Some(34)),
        ("/tmp/bob_0bpm.muke", None),
        ("/tmp/bob_00bpm.muke", None),
    ];
    for (path, expected) in cases {
        let uri = Uri::from_file_path(path).unwrap();
        let actual_bpm = bpm_in_uri(&uri);
        assert_eq!(actual_bpm, expected);
    }
}

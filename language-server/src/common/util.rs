use anyhow::Result;
use crossbeam_channel::Sender;
use lsp_server::Message;
use lsp_types::{LogMessageNotification, LogMessageParams, Notification, Position, Range};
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

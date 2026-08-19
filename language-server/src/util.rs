use anyhow::Result;
use lsp_server::{Connection, Message};
use lsp_types::{LogMessageNotification, LogMessageParams, Notification, Position};
use tree_sitter::Point;

pub fn log_info(conn: &Connection, msg: String) -> Result<()> {
    conn.sender
        .send(Message::Notification(lsp_server::Notification::new(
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

pub fn _position_to_point(position: Position) -> Result<Point> {
    Ok(Point::new(
        position.line.try_into()?,
        position.character.try_into()?,
    ))
}

use std::{error::Error, fmt};
use tree_sitter::Node;

#[macro_export]
macro_rules! node_err {
    ($node:expr, $fmt:literal $(, $args:expr)* $(,)?) => {{
        let node: tree_sitter::Node = $node;
        let msg = format!($fmt, $($args),*);
        NodeError::new(node, msg)
    }};
}
#[derive(Debug)]
pub struct NodeError<'a> {
    pub node: Node<'a>,
    pub msg: String,
    next: Option<Box<NodeError<'a>>>,
}
impl<'a> NodeError<'a> {
    pub fn new(node: Node<'a>, msg: String) -> NodeError<'a> {
        NodeError {
            node,
            msg: msg,
            next: None,
        }
    }
    pub fn iter(&'a self) -> Iter<'a> {
        Iter { next: Some(self) }
    }
}
impl<'a> fmt::Display for NodeError<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (node, msg) in self.iter() {
            write!(
                f,
                "row {}, col {}: {}\n",
                node.range().start_point.row,
                node.range().start_point.column,
                msg,
            )?;
        }
        Ok(())
    }
}
impl<'a> Error for NodeError<'a> {}

pub struct Iter<'a> {
    next: Option<&'a NodeError<'a>>
}
impl<'a> Iterator for Iter<'a> {
    type Item = (&'a Node<'a>, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        self.next.map(|next| {
            self.next = next.next.as_deref();
            (&next.node, next.msg.as_str())
        })
    }
}
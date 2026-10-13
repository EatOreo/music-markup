use std::{error::Error, fmt};
use color_eyre::eyre::eyre;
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
    node: Node<'a>,
    msg: String,
    next: Option<Box<NodeError<'a>>>,
}

impl<'a> fmt::Display for NodeError<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (node, msg) in self.iter() {
            write!(
                f,
                "[{},{}]: {}\n",
                node.range().start_point.row + 1,
                node.range().start_point.column + 1,
                msg,
            )?;
        }
        Ok(())
    }
}
impl<'a> Error for NodeError<'a> {}

impl<'a> NodeError<'a> {
    pub fn new(node: Node<'a>, msg: String) -> Self {
        NodeError {
            node,
            msg: msg,
            next: None,
        }
    }

    pub fn merge(mut self, other: Self) -> Self {
        let mut at = &mut self;
        while let Some(ref mut next) = at.next {
            at = next
        }
        at.next = Some(Box::new(other));
        self
    }

    pub fn iter(&'a self) -> Iter<'a> {
        Iter { next: Some(self) }
    }
}

impl<'a> IntoIterator for NodeError<'a> {
    type Item = (Node<'a>, String);
    type IntoIter = IntoIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        IntoIter {next: Some(self)}
    }
}

pub struct Iter<'a> {
    next: Option<&'a NodeError<'a>>,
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
pub struct IntoIter<'a> {
    next: Option<NodeError<'a>>,
}
impl<'a> Iterator for IntoIter<'a> {
    type Item = (Node<'a>, String);

    fn next(&mut self) -> Option<Self::Item> {
        self.next.take().map(|next| {
            self.next = next.next.map(|n| *n);
            (next.node, next.msg)
        })
    }
}

impl<'a> TryFrom<Vec<NodeError<'a>>> for NodeError<'a> {
    type Error = color_eyre::Report;

    fn try_from(node_erros: Vec<NodeError<'a>>) -> Result<Self, Self::Error> {
        node_erros
            .into_iter()
            .reduce(|errs, err| err.merge(errs))
            .ok_or_else(|| eyre!("tried to create empty node error"))
    }
}

use anyhow::{Error, anyhow};
use std::marker::PhantomData;
use tree_sitter::Node;

pub struct NodeWrap<'a, T> {
    pub node: Node<'a>,
    pub term_type: PhantomData<T>,
}
impl<'a, T> NodeWrap<'a, T> {
    fn new(node: Node<'a>) -> NodeWrap<'a, T> {
        NodeWrap {
            node,
            term_type: PhantomData,
        }
    }
}

pub enum Term<'a> {
    Sequence(NodeWrap<'a, Seq>),
    Bar(NodeWrap<'a, Bar>),
    Hit,
    Pause,
    Unimplemented(Error),
}

impl<'a> From<Node<'a>> for Term<'a> {
    fn from(node: Node<'a>) -> Self {
        match node.kind() {
            "sequence" => Term::Sequence(NodeWrap::<'a, Seq>::new(node)),
            "bar" => Term::Bar(NodeWrap::<'a, Bar>::new(node)),
            "hit" => Term::Hit,
            "pause" => Term::Pause,
            unimplemented => Term::Unimplemented(anyhow!("{unimplemented} node is unimplemented!")),
        }
    }
}

pub struct Seq;
impl<'a> NodeWrap<'a, Seq> {
    pub fn bar(&self, i: u32) -> Option<Node<'a>> {
        self.node.named_child(i)
    }
    pub fn bars(&self) -> Vec<Node<'a>> {
        self.node.named_children(&mut self.node.walk()).collect()
    }
}
pub struct Bar;
impl<'a> NodeWrap<'a, Bar> {
    pub fn beat(&self, i: u32) -> Option<Node<'a>> {
        self.node.named_child(i)
    }
    pub fn beats(&self) -> Vec<Node<'a>> {
        self.node.named_children(&mut self.node.walk()).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        assert_eq, matches,
        sync::{Mutex, OnceLock},
    };

    use super::*;
    use tree_sitter::{Parser, Tree};

    static PARSER: OnceLock<Mutex<Parser>> = OnceLock::new();
    fn parser() -> &'static Mutex<Parser> {
        PARSER.get_or_init(|| {
            let mut parser = Parser::new();
            parser
                .set_language(&tree_sitter_muke::LANGUAGE.into())
                .unwrap();
            Mutex::new(parser)
        })
    }
    fn parse_tree(doc_body: &str) -> Tree {
        parser().lock().unwrap().parse(doc_body, None).unwrap()
    }

    #[test]
    fn test_sequence() {
        let doc_body = "|xx x|";
        let tree = parse_tree(doc_body);
        let node = tree.root_node().named_child(0).unwrap();
        let term: Term = node.into();

        match term {
            Term::Sequence(seq) => {
                let bars = seq.bars();
                assert_eq!(bars.len(), 1);
                let bar: Term = bars[0].into();
                match bar {
                    Term::Bar(bar) => {
                        let beats = bar.beats();
                        assert_eq!(beats.len(), 4);
                        assert!(matches!(
                            beats.iter().map(|b| (*b).into()).collect::<Vec<Term>>()[..],
                            [Term::Hit, Term::Hit, Term::Pause, Term::Hit]
                        ));
                    }
                    _ => assert!(matches!(bar, Term::Bar(_))),
                }
            }
            _ => assert!(matches!(term, Term::Sequence(_))),
        }
    }
}

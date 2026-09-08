pub mod type_system;
use anyhow::{Error, anyhow};
use std::marker::PhantomData;
use tree_sitter::Node;

// TODO: Sequence should be the only real term?? bars, beat,... are only inside sequences?
pub enum Term<'a> {
    SourceFile(NodeWrap<'a, Source>),
    Sequence(NodeWrap<'a, Seq>),
    Bar(NodeWrap<'a, Bar>),
    Hit,
    Pause,
    Unimplemented(Error),
}

impl<'a> From<Node<'a>> for Term<'a> {
    fn from(node: Node<'a>) -> Self {
        match node.kind() {
            "source_file" => Term::SourceFile(NodeWrap::<'a, Source>::new(node)),
            "sequence" => Term::Sequence(NodeWrap::<'a, Seq>::new(node)),
            "bar" => Term::Bar(NodeWrap::<'a, Bar>::new(node)),
            "hit" => Term::Hit,
            "pause" => Term::Pause,
            unimplemented => Term::Unimplemented(anyhow!("{unimplemented} node is unimplemented!")),
        }
    }
}

pub struct Source;
impl<'a> NodeWrap<'a, Source> {
    pub fn exp(&self) -> Option<Node<'a>> {
        self.node.named_child(0)
    }
}
pub struct Seq;
impl<'a> NodeWrap<'a, Seq> {
    pub fn _bar(&self, i: u32) -> Option<Node<'a>> {
        self.node.named_child(i)
    }
    pub fn bars(&self) -> Vec<Node<'a>> {
        self.node.named_children(&mut self.node.walk()).collect()
    }
}
pub struct Bar;
impl<'a> NodeWrap<'a, Bar> {
    pub fn _beat(&self, i: u32) -> Option<Node<'a>> {
        self.node.named_child(i)
    }
    pub fn beats(&self) -> Vec<Node<'a>> {
        self.node.named_children(&mut self.node.walk()).collect()
    }
}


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

#[cfg(test)]
mod tests {
    use std::{
        matches,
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

    fn terms<'a>(nodes: Vec<Node<'a>>) -> Vec<Term<'a>> {
        nodes.iter().map(|b| (*b).into()).collect()
    }

    #[test]
    fn test_sequence() {
        let doc_body = "|ks k| hs |";
        let tree = parse_tree(doc_body);
        let node = tree.root_node().named_child(0).unwrap();
        let term: Term = node.into();

        match term {
            Term::Sequence(seq) => {
                let bars = terms(seq.bars());
                match &bars[..] {
                    [Term::Bar(bar1), Term::Bar(bar2)] => {
                        assert!(matches!(
                            terms(bar1.beats())[..],
                            [Term::Hit, Term::Hit, Term::Pause, Term::Hit]
                        ));
                        assert!(matches!(
                            terms(bar2.beats())[..],
                            [Term::Pause, Term::Hit, Term::Hit, Term::Pause]
                        ));
                    }
                    _ => assert!(matches!(bars[..], [Term::Bar(_)])),
                }
            }
            _ => assert!(matches!(term, Term::Sequence(_))),
        }
    }
}

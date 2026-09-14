pub mod type_system;
use anyhow::{Error, anyhow};
use std::marker::PhantomData;
use tree_sitter::Node;

pub enum Term<'a> {
    Sequence(NodeWrap<'a, Sequence>),
    SeqMix(NodeWrap<'a, SeqMix>),
    Instrument(NodeWrap<'a, Instrument>),
    SeqApp(NodeWrap<'a, SequenceApplication>),
    Unimplemented(Error),
}

impl<'a> From<Node<'a>> for Term<'a> {
    fn from(node: Node<'a>) -> Self {
        match node.kind() {
            "sequence" => Term::Sequence(NodeWrap::<'a, Sequence>::new(node)),
            "seq_mix" => Term::SeqMix(NodeWrap::<'a, SeqMix>::new(node)),
            "instrument" => Term::Instrument(NodeWrap::<'a, Instrument>::new(node)),
            "sequence_application" => Term::SeqApp(NodeWrap::<'a, SequenceApplication>::new(node)),
            unimplemented => Term::Unimplemented(anyhow!("{unimplemented} node is unimplemented!")),
        }
    }
}

pub struct Sequence;
impl<'a> NodeWrap<'a, Sequence> {
    pub fn bar(&self, i: u32) -> Option<NodeWrap<'a, Bar>> {
        self.node
            .named_child(i)
            .map(|b| NodeWrap::<'a, Bar>::new(b))
    }
    pub fn bars(&self) -> Vec<NodeWrap<'a, Bar>> {
        self.node
            .named_children(&mut self.node.walk())
            .map(|b| NodeWrap::<'a, Bar>::new(b))
            .collect()
    }
}
pub struct Bar;
impl<'a> NodeWrap<'a, Bar> {
    pub fn beat(&self, i: u32) -> Option<NodeWrap<'a, Beat>> {
        self.node
            .named_child(i)
            .map(|b| NodeWrap::<'a, Beat>::new(b))
    }
    pub fn beats(&self) -> Vec<NodeWrap<'a, Beat>> {
        self.node
            .named_children(&mut self.node.walk())
            .map(|b| NodeWrap::<'a, Beat>::new(b))
            .collect()
    }
}
pub struct Beat;
impl<'a> NodeWrap<'a, Beat> {
    pub fn hit(&self, doc_body: &str) -> Option<char> {
        (self.node.kind() == "hit")
            .then(|| doc_body[self.node.byte_range()].chars().next().unwrap())
    }
}
pub struct SequenceApplication;
impl<'a> NodeWrap<'a, SequenceApplication> {
    pub fn left(&self) -> Node<'a> {
        self.node.named_child(0).unwrap()
    }
    pub fn right(&self) -> Node<'a> {
        self.node.named_child(1).unwrap()
    }
}
pub struct SeqMix;
impl<'a> NodeWrap<'a, SeqMix> {
    pub fn _get(&self, i: u32) -> Option<Node<'a>> {
        self.node.named_child(i)
    }
    pub fn seqs(&self) -> Vec<Node<'a>> {
        self.node.named_children(&mut self.node.walk()).collect()
    }
}
pub struct Instrument;
impl<'a> NodeWrap<'a, Instrument> {
    pub fn _key(&self, doc_body: &str, key: char) -> Option<NodeWrap<'a, InstrumentKey>> {
        self.node
            .named_children(&mut self.node.walk())
            .map(|b| NodeWrap::<'a, InstrumentKey>::new(b))
            .find(|k| k.key(doc_body) == key)
    }
    pub fn keys(&self) -> Vec<NodeWrap<'a, InstrumentKey>> {
        self.node
            .named_children(&mut self.node.walk())
            .map(|b| NodeWrap::<'a, InstrumentKey>::new(b))
            .collect()
    }
}
pub struct InstrumentKey;
impl<'a> NodeWrap<'a, InstrumentKey> {
    pub fn key_node(&self) -> Node<'a> {
        self.node.named_child(0).unwrap()
    }
    pub fn file_path_node(&self) -> Option<Node<'a>> {
        self.node.named_child(1)?.named_child(0)
    }
    pub fn key(&self, doc_body: &str) -> char {
        doc_body[self.key_node().byte_range()]
            .chars()
            .next()
            .unwrap()
    }
    pub fn file_path(&self, doc_body: &str) -> Option<String> {
        self.file_path_node()
            .map(|p| doc_body[p.byte_range()].to_owned())
    }
}

pub struct NodeWrap<'a, T> {
    pub node: Node<'a>,
    pub term_type: PhantomData<T>,
}
impl<'a, T> NodeWrap<'a, T> {
    pub fn new(node: Node<'a>) -> NodeWrap<'a, T> {
        NodeWrap {
            node,
            term_type: PhantomData,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        assert_eq, matches, sync::{Mutex, OnceLock},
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
    fn test_single_sequence() {
        let doc_body = "|ks k| hs |";
        let tree = parse_tree(doc_body);
        let node = tree.root_node().named_child(0).unwrap();
        let term: Term = node.into();

        match term {
            Term::Sequence(seq) => {
                let bars: Vec<Option<char>> = seq
                    .bars()
                    .iter()
                    .flat_map(|b| b.beats())
                    .map(|b| b.hit(doc_body))
                    .collect();
                assert!(matches!(
                    bars[..],
                    [
                        Some('k'),
                        Some('s'),
                        None,
                        Some('k'),
                        None,
                        Some('h'),
                        Some('s'),
                        None
                    ]
                ))
            }
            _ => assert!(matches!(term, Term::Sequence(_))),
        }
    }
    
    #[test]
    fn test_inst() {
        let doc_body = "Inst { k => file(../samples/kick.wav), s => file(../samples/snare.wav), }";
        let tree = parse_tree(doc_body);
        let node = tree.root_node().named_child(0).unwrap();
        let term: Term = node.into();

        match term {
            Term::Instrument(inst) => {
                let kick = inst._key(doc_body, 'k').unwrap();
                assert_eq!(kick.key(doc_body), 'k');
                assert_eq!(kick.file_path(doc_body), Some("../samples/kick.wav".to_owned()));
                let snare = inst._key(doc_body, 's').unwrap();
                assert_eq!(snare.key(doc_body), 's');
                assert_eq!(snare.file_path(doc_body), Some("../samples/snare.wav".to_owned()));
            }
            _ => assert!(matches!(term, Term::Sequence(_))),
        }
    }
}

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

// TODO: think about which terms are values? and how should the sound engine evaluate to these? partially every beat?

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
    pub fn source_node(&self) -> Option<Node<'a>> {
        // TODO: this should have a WodeWrap that is either a File or Sine with function for getting inside of file(...) (named_child(0))
        self.node.named_child(1)
    }
    pub fn key(&self, doc_body: &str) -> char {
        doc_body[self.key_node().byte_range()]
            .chars()
            .next()
            .unwrap()
    }
    pub fn source(&self, doc_body: &str) -> Option<InstrumentKeySource> {
        let node = self.source_node()?;
        match node.kind() {
            "file" => Some(InstrumentKeySource::File(
                doc_body[node.named_child(0)?.byte_range()].to_owned(),
            )),
            "sine" => Some(InstrumentKeySource::Sine(
                doc_body[node.named_child(0)?.byte_range()]
                    .to_owned()
                    .parse()
                    .ok()?,
            )),
            _ => None,
        }
    }
}
pub enum InstrumentKeySource {
    File(String),
    Sine(f32),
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
    fn test_seq_mix() {
        let doc_body = "Seq { 
                // |ssss|,
                |ks k| hs |,
                |hhhh|,
            }";
        let tree = parse_tree(doc_body);
        let node = tree.root_node().named_child(0).unwrap();
        let term: Term = node.into();

        match term {
            Term::SeqMix(seq_mix) => {
                let seq1: Term = seq_mix.seqs()[0].into();
                match seq1 {
                    Term::Sequence(seq1) => {
                        let bars: Vec<Option<char>> = seq1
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
                    _ => assert!(matches!(seq1, Term::Sequence(_))),
                }
                let seq2: Term = seq_mix.seqs()[1].into();
                match seq2 {
                    Term::Sequence(seq2) => {
                        let bars: Vec<Option<char>> = seq2
                            .bars()
                            .iter()
                            .flat_map(|b| b.beats())
                            .map(|b| b.hit(doc_body))
                            .collect();
                        assert!(matches!(
                            bars[..],
                            [Some('h'), Some('h'), Some('h'), Some('h'),]
                        ))
                    }
                    _ => assert!(matches!(seq2, Term::Sequence(_))),
                }
            }
            _ => assert!(matches!(term, Term::Sequence(_))),
        }
    }

    #[test]
    fn test_inst() {
        let doc_body = "Inst { 
                k => file(../samples/kick.wav),
                // c => file(../samples/clap.wav),
                s => sine(440),
            }";
        let tree = parse_tree(doc_body);
        let node = tree.root_node().named_child(0).unwrap();
        let term: Term = node.into();

        match term {
            Term::Instrument(inst) => {
                let kick = inst._key(doc_body, 'k').unwrap();
                assert_eq!(kick.key(doc_body), 'k');
                match kick.source(doc_body) {
                    Some(InstrumentKeySource::File(path)) => {
                        assert_eq!(path, "../samples/kick.wav")
                    }
                    _ => assert!(matches!(
                        kick.source(doc_body),
                        Some(InstrumentKeySource::File(_))
                    )),
                }
                let snare = inst._key(doc_body, 's').unwrap();
                assert_eq!(snare.key(doc_body), 's');
                assert!(matches!(
                    snare.source(doc_body),
                    Some(InstrumentKeySource::Sine(440.0))
                ));
            }
            _ => assert!(matches!(term, Term::Sequence(_))),
        }
    }
    #[test]
    fn test_seq_app_1() {
        let doc_body = "Inst { k => file(kick.mp3), } ! |k   |";
        let tree = parse_tree(doc_body);
        let node = tree.root_node().named_child(0).unwrap();
        let term: Term = node.into();

        match term {
            Term::SeqApp(seq_app) => {
                assert!(matches!(seq_app.left().into(), Term::Instrument(_)));
                assert!(matches!(seq_app.right().into(), Term::Sequence(_)));
            }
            _ => assert!(matches!(term, Term::SeqApp(_))),
        }
    }
    #[test]
    fn test_seq_app_2() {
        let doc_body =  "Inst {
                k => file(kick.mp3),
                s => sine(440.0)
            }
            // apply sequence below
            ! Seq {
                |k   |,
                |hhhh|hhh |,
            }";
        let tree = parse_tree(doc_body);
        let node = tree.root_node().named_child(0).unwrap();
        let term: Term = node.into();

        match term {
            Term::SeqApp(seq_app) => {
                assert!(matches!(seq_app.left().into(), Term::Instrument(_)));
                assert!(matches!(seq_app.right().into(), Term::SeqMix(_)));
            }
            _ => assert!(matches!(term, Term::SeqApp(_))),
        }
    }
}

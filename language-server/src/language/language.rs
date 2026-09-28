use crate::{common::node_error::NodeError, node_err};
use std::{marker::PhantomData, num::ParseFloatError};
use tree_sitter::Node;

pub enum Term<'a> {
    Sequence(NodeWrap<'a, Sequence>),
    SeqMix(NodeWrap<'a, SeqMix>),
    Instrument(NodeWrap<'a, Instrument>),
    SeqApp(NodeWrap<'a, SequenceApplication>),
}

impl<'a> TryFrom<Node<'a>> for Term<'a> {
    type Error = NodeError<'a>;

    fn try_from(node: Node<'a>) -> Result<Self, Self::Error> {
        match node.kind() {
            "sequence" => Ok(Term::Sequence(NodeWrap::<'a, Sequence>::new(node))),
            "seq_mix" => Ok(Term::SeqMix(NodeWrap::<'a, SeqMix>::new(node))),
            "instrument" => Ok(Term::Instrument(NodeWrap::<'a, Instrument>::new(node))),
            "sequence_application" => {
                Ok(Term::SeqApp(NodeWrap::<'a, SequenceApplication>::new(node)))
            }
            unimplemented => Err(node_err!(
                node,
                "Parse Error: {unimplemented} node is unimplemented!"
            )),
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
pub enum Beat {
    Hit(char),
    Pause,
    Sustain,
}
impl<'a> NodeWrap<'a, Beat> {
    pub fn hit(&self, doc_body: &str) -> Result<Beat, NodeError<'a>> {
        match self.node.kind() {
            "hit" => doc_body[self.node.byte_range()]
                .chars()
                .next()
                .ok_or_else(|| node_err!(self.node, "Parse Error: failed to get the char of hit"))
                .map(Beat::Hit),
            "pause" => Ok(Beat::Pause),
            "sustain" => Ok(Beat::Sustain),
            unimplemented => Err(node_err!(
                self.node,
                "Parse Error: beat of kind {} is neither of kind hit, pause or sustain",
                unimplemented
            )),
        }
    }
}
pub struct SequenceApplication;
impl<'a> NodeWrap<'a, SequenceApplication> {
    pub fn left(&self) -> Result<Node<'a>, NodeError<'a>> {
        self.node.named_child(0).ok_or_else(|| {
            node_err!(
                self.node,
                "Parse Error: sequence application has no left term!"
            )
        })
    }
    pub fn right(&self) -> Result<Node<'a>, NodeError<'a>> {
        self.node.named_child(1).ok_or_else(|| {
            node_err!(
                self.node,
                "Parse Error: sequence application has no right term!"
            )
        })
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
    pub fn keys(&self) -> Vec<NodeWrap<'a, InstrumentKey>> {
        self.node
            .named_children(&mut self.node.walk())
            .map(|b| NodeWrap::<'a, InstrumentKey>::new(b))
            .collect()
    }
}
pub struct InstrumentKey;
impl<'a> NodeWrap<'a, InstrumentKey> {
    pub fn key_node(&self) -> Result<Node<'a>, NodeError<'a>> {
        self.node
            .named_child(0)
            .ok_or_else(|| node_err!(self.node, "Parse Error: instrument key has no key term!"))
    }
    pub fn source_node(&self) -> Result<Node<'a>, NodeError<'a>> {
        // TODO: this should have a WodeWrap that is either a File or Sine with function for getting inside of file(...) (named_child(0))
        self.node
            .named_child(1)
            .ok_or_else(|| node_err!(self.node, "Parse Error: instrument key has no source!"))
    }
    pub fn key(&self, doc_body: &str) -> Result<char, NodeError<'a>> {
        let key_node = self.key_node()?;
        doc_body[key_node.byte_range()]
            .chars()
            .next()
            .ok_or_else(|| {
                node_err!(
                    key_node,
                    "Parse Error: failed to read key char of instrument key"
                )
            })
    }
    pub fn source(&self, doc_body: &str) -> Result<InstrumentKeySource, NodeError<'a>> {
        let node = self.source_node()?;
        match node.kind() {
            "file" => Ok(InstrumentKeySource::File(
                doc_body[node.named_child(0).unwrap().byte_range()].to_owned(), // temporary unwrap
            )),
            "sine" => Ok(InstrumentKeySource::Sine(
                doc_body[node.named_child(0).unwrap().byte_range()] // temporary unwrap
                    .to_owned()
                    .parse()
                    .map_err(|e: ParseFloatError| NodeError::new(node, e.to_string()))?,
            )),
            constr => Err(node_err!(node, "{constr} is not valid source constructor")),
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

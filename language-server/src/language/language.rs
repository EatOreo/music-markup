use crate::{common::node_error::NodeError, node_err};
use std::{marker::PhantomData, num::ParseFloatError};
use tree_sitter::Node;

pub enum Term<'a> {
    Sequence(NodeWrap<'a, Sequence>),
    SeqMix(NodeWrap<'a, SeqMix>),
    Instrument(NodeWrap<'a, Instrument>),
    SeqApp(NodeWrap<'a, SequenceApplication>),
    File(NodeWrap<'a, File>),
    Sine(NodeWrap<'a, Sine>),
    Float(NodeWrap<'a, Float>),
    ExtApp(NodeWrap<'a, ExtApplication>),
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
            "file" => Ok(Term::File(NodeWrap::<'a, File>::new(node))),
            "sine" => Ok(Term::Sine(NodeWrap::<'a, Sine>::new(node))),
            "float" => Ok(Term::Float(NodeWrap::<'a, Float>::new(node))),
            "ext_application" => Ok(Term::ExtApp(NodeWrap::<'a, ExtApplication>::new(node))),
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
    pub fn source(&self) -> Result<Node<'a>, NodeError<'a>> {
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
}
pub struct File {}
impl<'a> NodeWrap<'a, File> {
    pub fn path(&self) -> Result<NodeWrap<'a, FilePath>, NodeError<'a>> {
        self.node
            .named_child(0)
            .map(|p| NodeWrap::<'a, FilePath>::new(p))
            .ok_or_else(|| {
                node_err!(
                    self.node,
                    "Parse Error: file constructor has no file_path term!"
                )
            })
    }
}
pub struct FilePath {}
impl<'a> NodeWrap<'a, FilePath> {
    pub fn value<'b>(&self, doc_body: &'b str) -> &'b str {
        &doc_body[self.node.byte_range()]
    }
}
pub struct Sine {}
impl<'a> NodeWrap<'a, Sine> {
    pub fn frequency(&self) -> Result<Node<'a>, NodeError<'a>> {
        self.node.named_child(0).ok_or_else(|| {
            node_err!(
                self.node,
                "Parse Error: file constructor has no frequency term!"
            )
        })
    }
}
pub struct Float {}
impl<'a> NodeWrap<'a, Float> {
    pub fn value(&self, doc_body: &str) -> Result<f32, NodeError<'a>> {
        doc_body[self.node.byte_range()]
            .parse()
            .map_err(|e: ParseFloatError| NodeError::new(self.node, e.to_string()))
    }
}
pub struct ExtApplication {}
impl<'a> NodeWrap<'a, ExtApplication> {
    pub fn caller(&self) -> Result<Node<'a>, NodeError<'a>> {
        self.node.named_child(0).ok_or_else(|| {
            node_err!(
                self.node,
                "Parse Error: file extension application has no caller term! (left side)"
            )
        })
    }
    pub fn name(&self, doc_body: &str) -> Result<ExtName, NodeError<'a>> {
        let name_node = self
            .node
            .named_child(1)
            .ok_or_else(|| node_err!(self.node, "Parse Error: extension has no name term!"))?;
        match &doc_body[name_node.byte_range()] {
            "amplify" => Ok(ExtName::Amplify),
            "skip_secs" => Ok(ExtName::SkipSecs),
            "reverb" => Ok(ExtName::Reverb),
            unimplemented => Err(node_err!(
                name_node,
                "{unimplemented} is not the name of an existing extension"
            )),
        }
    }
    pub fn args(&self) -> Result<NodeWrap<'a, FunctionArgs>, NodeError<'a>> {
        self.node
            .named_child(2)
            .map(|a| NodeWrap::<'a, FunctionArgs>::new(a))
            .ok_or_else(|| {
                node_err!(
                    self.node,
                    "Parse Error: file extension application has no args! (right side)"
                )
            })
    }
}
pub enum ExtName {
    Amplify,
    SkipSecs,
    Reverb,
}
pub struct FunctionArgs {}
impl<'a> NodeWrap<'a, FunctionArgs> {
    pub fn all(&self) -> Vec<Node<'a>> {
        self.node.named_children(&mut self.node.walk()).collect()
    }
    pub fn at(&self, i: u32) -> Option<Node<'a>> {
        self.node.named_child(i)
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

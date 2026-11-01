use crate::{common::node_error::NodeError, node_err};
use std::{marker::PhantomData, num::ParseFloatError};
use tree_sitter::Node;

pub enum Term<'a> {
    Sequence(NodeWrap<'a, Sequence>),
    SeqMix(NodeWrap<'a, SeqMix>),
    Instrument(NodeWrap<'a, Instrument>),
    SeqApp(NodeWrap<'a, SequenceApplication>),
    Float(NodeWrap<'a, Float>),
    FilePath(NodeWrap<'a, FilePath>),
    ExtApp(NodeWrap<'a, ExtApplication>),
    FunctionApp(NodeWrap<'a, FunctionApplication>),
    PlusOp(NodeWrap<'a, BinOp>),
    MultOp(NodeWrap<'a, BinOp>),
}

impl<'a> TryFrom<Node<'a>> for Term<'a> {
    type Error = NodeError<'a>;

    fn try_from(node: Node<'a>) -> Result<Self, Self::Error> {
        match node.kind() {
            "sequence" => Ok(Term::Sequence(NodeWrap::<Sequence>::new(node))),
            "seq_mix" => Ok(Term::SeqMix(NodeWrap::<SeqMix>::new(node))),
            "instrument" => Ok(Term::Instrument(NodeWrap::<Instrument>::new(node))),
            "sequence_application" => {
                Ok(Term::SeqApp(NodeWrap::<SequenceApplication>::new(node)))
            }
            "float" => Ok(Term::Float(NodeWrap::<Float>::new(node))),
            "file_path" => Ok(Term::FilePath(NodeWrap::<FilePath>::new(node))),
            "ext_application" => Ok(Term::ExtApp(NodeWrap::<ExtApplication>::new(node))),
            "function_application" => Ok(Term::FunctionApp(NodeWrap::<FunctionApplication>::new(node))),
            "plus_op" => Ok(Term::PlusOp(NodeWrap::<BinOp>::new(node))),
            "mult_op" => Ok(Term::MultOp(NodeWrap::<BinOp>::new(node))),
            unimplemented => Err(node_err!(
                node,
                "Parse Error: {unimplemented} node is unimplemented!"
            )),
        }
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
pub struct FilePath {}
impl<'a> NodeWrap<'a, FilePath> {
    pub fn path<'b>(&self, doc_body: &'b str) -> Result<&'b str, NodeError<'a>> {
        let file_path_str = self.node.named_child(0).ok_or_else(|| node_err!(self.node, "Parse Error: file path has no file path str"))?;
        Ok(&doc_body[file_path_str.byte_range()])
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
                "Parse Error: extension application has no caller term! (left side)"
            )
        })
    }
    pub fn name(&self) -> Result<NodeWrap<'a, ExtName>, NodeError<'a>> {
        self.node
            .named_child(1)
            .map(|a| NodeWrap::<'a, ExtName>::new(a))
            .ok_or_else(|| node_err!(self.node, "Parse Error: extension has no name term!"))
    }
    pub fn args(&self) -> Option<NodeWrap<'a, FunctionArgs>> {
        self.node
            .named_child(2)
            .map(|a| NodeWrap::<'a, FunctionArgs>::new(a))
    }
}
pub struct ExtName {}
impl<'a> NodeWrap<'a, ExtName> {
    pub fn value<'b>(&self, doc_body: &'b str) -> &'b str {
        &doc_body[self.node.byte_range()]
    }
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
pub struct FunctionApplication {}
impl<'a> NodeWrap<'a, FunctionApplication> {
    pub fn name(&self) -> Result<NodeWrap<'a, ExtName>, NodeError<'a>> {
        self.node
            .named_child(0)
            .map(|a| NodeWrap::<'a, ExtName>::new(a))
            .ok_or_else(|| node_err!(self.node, "Parse Error: function application has no name term!"))
    }
    pub fn args(&self) -> Option<NodeWrap<'a, FunctionArgs>> {
        self.node
            .named_child(1)
            .map(|a| NodeWrap::<'a, FunctionArgs>::new(a))
    }
}

pub struct BinOp {}
impl<'a> NodeWrap<'a, BinOp> {
    pub fn left(&self) -> Result<Node<'a>, NodeError<'a>> {
        self.node.named_child(0).ok_or_else(|| {
            node_err!(
                self.node,
                "Parse Error: binary operator has no left term! (left side)"
            )
        })
    }
    pub fn right(&self) -> Result<Node<'a>, NodeError<'a>> {
        self.node.named_child(1).ok_or_else(|| {
            node_err!(
                self.node,
                "Parse Error: binary operator has no right term! (right side)"
            )
        })
    }
}
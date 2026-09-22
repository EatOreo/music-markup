use crate::{
    common::{
        state::Doc,
        util::{point_to_position, range_of_node},
    },
    language::{
        language::Term,
        type_system::{Type, types},
    },
    sound_engine::{
        eval_playable::Value::{Play, SeqSlice},
        instrument::{BufferedFileCache, NodeInstrument},
    },
};
use anyhow::{Result, anyhow};
use core::panic;
use lsp_types::Range;
use std::{collections::LinkedList, num::NonZero, vec};
use tree_sitter::Node;

// TODO: think about which terms are values? and how should the sound engine evaluate to these? partially every beat?
// The global beat (g_beat) has an effect on evaluation on terms but still all well typed terms should evaluate to a value
pub enum Value {
    Play(NodeInstrument, LinkedList<KeyHit>),
    SeqSlice(LinkedList<KeyHit>), // the slice of a sequence which is playing at the global beat
    Instrument(NodeInstrument),
}

#[derive(Clone, Copy)]
pub struct KeyHit {
    key: char,
    duration: NonZero<u32>,
    document_range: Range, // for highlighting the key while playing sequence
}

// TODO: replace with one big recursive eval function that returns a Value ^^ (considering the g_beat so it is partial)
pub fn eval<'a>(
    node: Node<'a>,
    doc_body: &'a str,
    g_beat: &u32,
    source_cache: &BufferedFileCache,
) -> Result<Value> {
    match Term::from(node) {
        Term::Sequence(seq) => {
            let bar = seq.bar(0).ok_or(anyhow!("sequence has no bars"))?;
            let sig: u32 = bar.beats().len().try_into()?;
            let bars = seq.bars();
            let len: u32 = bars.len().try_into()?;
            let bar = g_beat % (len * sig) / sig;
            let _beat = g_beat % sig;
            let beat = seq
                .bar(bar)
                .and_then(|b| b.beat(_beat))
                .ok_or(anyhow!("error getting beat at bar {bar} beat {_beat}"))?;

            if let Some(key) = beat.hit(doc_body) {
                let key_hit = KeyHit {
                    key,
                    duration: NonZero::new(1).unwrap(),
                    document_range: range_of_node(beat.node)?,
                };
                Ok(SeqSlice(LinkedList::from([key_hit])))
            } else {
                Ok(SeqSlice(LinkedList::new()))
            }
        }
        Term::SeqMix(seq_mix) => {
            let mut key_hits: LinkedList<KeyHit> = LinkedList::new();
            for s in seq_mix.seqs() {
                let Ok(SeqSlice(mut _key_hits)) =
                    eval(s, doc_body, g_beat, source_cache)
                else {
                    return Err(anyhow!("seq mix contains something that is not a sequence"));
                };
                key_hits.append(&mut _key_hits);
            }
            Ok(SeqSlice(key_hits))
        }
        Term::Instrument(inst) => Ok(Value::Instrument(
            NodeInstrument::try_make(
                inst,
                doc_body,
                source_cache.clone(),
                &mut vec![],
            )
            .ok_or(anyhow!(
                "making instrument failed, TODO: propagate error from try_make above"
            ))?,
        )),
        Term::SeqApp(seq_app) => {
            match (
                eval(seq_app.left(), doc_body, g_beat, source_cache)?,
                eval(seq_app.right(), doc_body, g_beat, source_cache)?,
            ) {
                (Value::Instrument(inst), SeqSlice(key_hits)) => Ok(Play(inst, key_hits)),
                _ => Err(anyhow!("not a valid sequence application")),
            }
        }
        Term::Unimplemented(err) => Err(err),
    }
}

pub fn eval_playable<'a>(
    doc: &'a Doc,
    g_beat: &u32,
    buffered_file_source_cache: BufferedFileCache,
    errors: &mut Vec<(Node<'a>, String)>,
) -> Option<(NodeInstrument, Vec<(char, NonZero<u32>, Range)>)> {
    // TODO: make struct for return vector, and return result not option
    let node = doc.tree.root_node().named_child(0)?;
    let Type::Playable = types(node, &mut vec![], &doc.body)? else {
        errors.push((node, "can only play terms of type Playable".to_owned()));
        return None;
    };
    if let Term::SeqApp(seq_app) = Term::from(node) {
        let Term::Instrument(inst_wrap) = Term::from(seq_app.left()) else {
            panic!("not possible in well typed program")
        };
        let inst =
            NodeInstrument::try_make(inst_wrap, &doc.body, buffered_file_source_cache, errors)?;

        let mut plays = vec![];
        eval_seq(seq_app.right(), g_beat, &doc.body, &mut plays);
        Some((inst, plays))
    } else {
        errors.push((
            node,
            "playing is only implemented for Sequence Applications".to_owned(),
        ));
        None
    }
}

// takes seq nodewrap(or seq_mix) (right side) returns all keys (nodes) played and how long
fn eval_seq<'a>(
    node: Node<'a>,
    g_beat: &u32,
    doc_body: &str,
    plays: &mut Vec<(char, NonZero<u32>, Range)>,
) {
    match Term::from(node) {
        Term::Sequence(seq) => {
            if let Some(play) = seq.bar(0).and_then(|b| {
                let sig: u32 = b.beats().len().try_into().ok()?;
                let bars = seq.bars();
                let len: u32 = bars.len().try_into().ok()?;
                let bar = g_beat % (len * sig) / sig;
                let _beat = g_beat % sig;
                let beat = seq.bar(bar).and_then(|b| b.beat(_beat))?;

                let key = beat.hit(doc_body)?;
                Some((
                    key,
                    NonZero::new(1)?, // fraction of beat the node is played
                    Range::new(
                        point_to_position(beat.node.start_position()).ok()?,
                        point_to_position(beat.node.end_position()).ok()?,
                    ),
                ))
            }) {
                plays.push(play);
            }
        }
        Term::SeqMix(seq_mix) => {
            for s in seq_mix.seqs() {
                eval_seq(s, g_beat, doc_body, plays);
            }
        }
        _ => panic!("assuming well typed program this should never happen"),
    }
}

use crate::common::node_error::NodeError;
use crate::language::language::Term;
use crate::node_err;
use crate::sound_engine::instrument::{BufferedFileCache, NodeInstrument};
use std::{collections::LinkedList, num::NonZero};
use tree_sitter::Node;
use tree_sitter::Range;

pub enum Value {
    Play(NodeInstrument, LinkedList<KeyHit>),
    SeqSlice(LinkedList<KeyHit>), // the slice of a sequence which is playing at the global beat
    Instrument(NodeInstrument),
}

#[derive(Clone, Copy)]
pub struct KeyHit {
    pub key: char,
    pub duration: NonZero<u32>,
    pub document_range: Range, // for highlighting the key while playing sequence
}

// The global beat (g_beat) has an effect on evaluation on terms but still all well typed terms should evaluate to a value
pub fn eval<'a>(
    node: Node<'a>,
    doc_body: &'a str,
    g_beat: &u32,
    source_cache: &BufferedFileCache,
) -> Result<Value, NodeError<'a>> {
    match Term::from(node) {
        Term::Sequence(seq) => {
            let bar = seq.bar(0).ok_or_else(|| node_err!(node, "sequence has no bars"))?;
            let sig = u32::try_from(bar.beats().len()).map_err(|e| NodeError::new(node, e.to_string()))?;
            let bars = seq.bars();
            let len = u32::try_from(bars.len()).map_err(|e| NodeError::new(node, e.to_string()))?;
            let bar = g_beat % (len * sig) / sig;
            let beat = g_beat % sig;
            let beat = seq
                .bar(bar)
                .and_then(|b| b.beat(beat))
                .ok_or_else(|| node_err!(node, "error getting beat at bar {bar} beat {beat}"))?;

            if let Some(key) = beat.hit(doc_body) {
                let key_hit = KeyHit {
                    key,
                    duration: NonZero::new(1).unwrap(),
                    document_range: beat.node.range(),
                };
                Ok(Value::SeqSlice(LinkedList::from([key_hit])))
            } else {
                Ok(Value::SeqSlice(LinkedList::new()))
            }
        }
        Term::SeqMix(seq_mix) => {
            let mut key_hits: LinkedList<KeyHit> = LinkedList::new();
            for s in seq_mix.seqs() {
                let Value::SeqSlice(mut _key_hits) = eval(s, doc_body, g_beat, source_cache)?
                else {
                    return Err(node_err!(s, "seq mix contains something that is not a sequence"))
                };
                key_hits.append(&mut _key_hits);
            }
            Ok(Value::SeqSlice(key_hits))
        }
        Term::Instrument(inst) => Ok(Value::Instrument(NodeInstrument::try_make(
            inst,
            doc_body,
            source_cache.clone(),
        )?)),
        Term::SeqApp(seq_app) => {
            match (
                eval(seq_app.left(), doc_body, g_beat, source_cache)?,
                eval(seq_app.right(), doc_body, g_beat, source_cache)?,
            ) {
                (Value::Instrument(inst), Value::SeqSlice(key_hits)) => {
                    Ok(Value::Play(inst, key_hits))
                }
                _ => Err(node_err!(node, "not a valid sequence application")),
            }
        }
        Term::Unimplemented(err) => Err(err),
    }
}

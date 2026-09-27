use crate::language::language::Term;
use crate::sound_engine::instrument::{BufferedFileCache, NodeInstrument};
use anyhow::{Context, Result, anyhow};
use std::fmt;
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


// TODO: not this context thing, instead homemade error type, actually maybe keep it?

#[derive(Debug)]
pub struct RangeCtx {
    pub range: Range,
}
impl<'a> From<Node<'a>> for RangeCtx {
    fn from(node: Node<'a>) -> Self {
        RangeCtx {
            range: node.range(),
        }
    }
}
impl fmt::Display for RangeCtx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "row {}, col {}",
            self.range.start_point.row, self.range.start_point.column,
        )
    }
}
// TODO: not this context thing, instead homemade error type, actually maybe keep it?

// The global beat (g_beat) has an effect on evaluation on terms but still all well typed terms should evaluate to a value
pub fn eval<'a>(
    node: Node<'a>,
    doc_body: &'a str,
    g_beat: &u32,
    source_cache: &BufferedFileCache,
) -> Result<Value> {
    // TODO: make error type Eval error (containing node and msg) and that should be the error type of the result
    let ctx = || RangeCtx::from(node);
    match Term::from(node) {
        Term::Sequence(seq) => {
            let bar = seq.bar(0).ok_or(anyhow!("sequence has no bars")).with_context(ctx)?;
            let sig: u32 = bar.beats().len().try_into()?;
            let bars = seq.bars();
            let len: u32 = bars.len().try_into()?;
            let bar = g_beat % (len * sig) / sig;
            let _beat = g_beat % sig;
            let beat = seq
                .bar(bar)
                .and_then(|b| b.beat(_beat))
                .ok_or(anyhow!("error getting beat at bar {bar} beat {_beat}")).with_context(ctx)?;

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
                let Ok(Value::SeqSlice(mut _key_hits)) = eval(s, doc_body, g_beat, source_cache)
                else {
                    return Err(anyhow!("seq mix contains something that is not a sequence"))
                        .with_context(|| RangeCtx::from(s));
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
                _ => Err(anyhow!("not a valid sequence application")).with_context(ctx),
            }
        }
        Term::Unimplemented(err) => Err(err),
    }
}

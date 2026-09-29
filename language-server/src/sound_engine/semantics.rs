use crate::common::node_error::NodeError;
use crate::language::language::{Beat, ExtName, NodeWrap, Term};
use crate::node_err;
use crate::sound_engine::instrument::{BufferedFileCache, NodeInstrument, SourceProducer};
use rodio::source::{Buffered, SineWave};
use rodio::{Decoder, Source};
use std::collections::HashMap;
use std::fs::File;
use std::time::Duration;
use std::{collections::LinkedList, num::NonZero};
use tree_sitter::Node;
use tree_sitter::Range;

pub enum Value {
    Play(NodeInstrument, LinkedList<KeyHit>),
    SeqSlice(LinkedList<KeyHit>), // the slice of a sequence which is playing at the global beat
    Instrument(NodeInstrument),
    Source(SourceProducer),
    Float(f32),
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
    source_cache: &mut BufferedFileCache,
) -> Result<Value, NodeError<'a>> {
    match Term::try_from(node)? {
        Term::Sequence(seq) => {
            let bar = seq
                .bar(0)
                .ok_or_else(|| node_err!(node, "sequence has no bars"))?;
            let sig = u32::try_from(bar.beats().len())
                .map_err(|e| NodeError::new(node, e.to_string()))?;
            if sig == 0 {
                return Err(node_err!(
                    bar.node,
                    "first bar is empty, time signature can not be 0"
                ));
            }
            let bars = seq.bars();
            let len = u32::try_from(bars.len()).map_err(|e| NodeError::new(node, e.to_string()))?;
            let bar = g_beat % (len * sig) / sig;
            let _beat = g_beat % sig;
            let beat = seq
                .bar(bar)
                .and_then(|b| b.beat(_beat))
                .ok_or_else(|| node_err!(node, "error getting beat at bar {bar} beat {_beat}"))?;

            if let Beat::Hit(key) = beat.hit(doc_body)? {
                let mut dura = 1;
                let mut at = beat.node;
                loop {
                    if dura + _beat > sig {
                        break;
                    }
                    let Some(next) = at.next_sibling() else { break };
                    let sustain = NodeWrap::<'a, Beat>::new(next);
                    let Ok(Beat::Sustain) = sustain.hit(doc_body) else {
                        break;
                    };
                    dura += 1;
                    at = next;
                }
                let key_hit = KeyHit {
                    key,
                    duration: NonZero::new(dura).unwrap(),
                    document_range: Range {
                        start_byte: beat.node.start_byte(),
                        end_byte: at.end_byte(),
                        start_point: beat.node.start_position(),
                        end_point: at.end_position(),
                    },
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
                    return Err(node_err!(
                        s,
                        "seq mix contains something that is not a sequence"
                    ));
                };
                key_hits.append(&mut _key_hits);
            }
            Ok(Value::SeqSlice(key_hits))
        }
        Term::Instrument(inst) => {
            let mut key_source_map = HashMap::new();
            for k in inst.keys() {
                let key = k.key(doc_body)?;
                let source = k.source()?;
                match eval(source, doc_body, g_beat, source_cache)? {
                    Value::Source(path) => {
                        let _ = key_source_map.insert(key, path);
                    }
                    _ => {
                        return Err(node_err!(source, "instrument key must map to Source value"));
                    }
                }
            }
            Ok(Value::Instrument(NodeInstrument::new(key_source_map)))
        }
        Term::SeqApp(seq_app) => {
            match (
                eval(seq_app.left()?, doc_body, g_beat, source_cache)?,
                eval(seq_app.right()?, doc_body, g_beat, source_cache)?,
            ) {
                (Value::Instrument(inst), Value::SeqSlice(key_hits)) => {
                    Ok(Value::Play(inst, key_hits))
                }
                _ => Err(node_err!(node, "not a valid sequence application")),
            }
        }
        Term::File(file) => {
            let path_node = file.path()?;
            let path = path_node.value(doc_body);
            let src = if let Some(source) = source_cache.get(path) {
                Buffered::clone(source)
            } else {
                // TODO: this should check relative to the source file not where the server is running!?!
                let file = match File::open(&path) {
                    Ok(file) => file,
                    Err(err) => {
                        return Err(node_err!(path_node.node, "{},\n    for path {}", err, path));
                    }
                };
                let source = match Decoder::try_from(file) {
                    Ok(source) => source.buffered(),
                    Err(err) => return Err(NodeError::new(node, err.to_string())),
                };
                source_cache.insert(path.to_owned(), Buffered::clone(&source));
                source
            };
            Ok(Value::Source(Box::new(move || {
                Box::new(Buffered::clone(&src))
            })))
        }
        Term::Sine(sine) => {
            let freq = sine.frequency()?;
            match eval(freq, doc_body, g_beat, source_cache)? {
                Value::Float(float) if float > 0.0 => Ok(Value::Source(Box::new(move || {
                    Box::new(SineWave::new(float).amplify(0.08))
                }))),
                _ => Err(node_err!(
                    freq,
                    "sine constructor argument must be positive Float value"
                )),
            }
        }
        Term::Float(float) => Ok(Value::Float(float.value(doc_body)?)),
        Term::ExtApp(ext_app) => match eval(ext_app.caller()?, doc_body, g_beat, source_cache)? {
            Value::Source(source_producer) => {
                let args = ext_app.args()?;
                let first_arg = args
                    .at(0)
                    .ok_or_else(|| node_err!(args.node, "missing first argument"))?;
                match ext_app.name(doc_body)? {
                    ExtName::Amplify => match eval(first_arg, doc_body, g_beat, source_cache)? {
                        Value::Float(amp_val) => {
                            return Ok(Value::Source(Box::new(move || {
                                Box::new(source_producer().amplify(amp_val))
                            })));
                        }
                        _ => {
                            return Err(node_err!(
                                first_arg,
                                "amplify takes a Float value as argument"
                            ));
                        }
                    },
                    ExtName::SkipSecs => match eval(first_arg, doc_body, g_beat, source_cache)? {
                        Value::Float(dura) => {
                            return Ok(Value::Source(Box::new(move || {
                                Box::new(
                                    source_producer().skip_duration(Duration::from_secs_f32(dura)),
                                )
                            })));
                        }
                        _ => {
                            return Err(node_err!(
                                first_arg,
                                "skip_secs takes a Float value as argument"
                            ));
                        }
                    },
                    ExtName::Reverb => {
                        let second_arg = args
                            .at(1)
                            .ok_or_else(|| node_err!(args.node, "missing second argument"))?;
                        match (
                            eval(first_arg, doc_body, g_beat, source_cache)?,
                            eval(second_arg, doc_body, g_beat, source_cache)?,
                        ) {
                            (Value::Float(_dura), Value::Float(_rev_val)) => {
                                return Err(node_err!(
                                    node,
                                    "well formed but reverb is not implemented due to it requires to be able to clone the source?"
                                ));
                                // return Ok(Value::Source(Box::new(move || {
                                //     Box::new(
                                //         source_producer()
                                //             .reverb(Duration::from_secs_f32(dura), rev_val),
                                //     )
                                // })));
                            }
                            _ => {
                                return Err(node_err!(
                                    first_arg,
                                    "reverb takes a Float value as argument"
                                ));
                            }
                        }
                    }
                }
            }
            _ => return Err(node_err!(node, "not defined here")),
        },
    }
}

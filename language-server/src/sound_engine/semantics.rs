use crate::common::node_error::NodeError;
use crate::language::language::{Beat, NodeWrap, Term};
use crate::node_err;
use crate::sound_engine::instrument::{BufferedFileCache, NodeInstrument, SourceBox};
use crate::sound_engine::value_store::ValueStore;
use rodio::source::{Buffered};
use rodio::{Decoder, Source};
use std::collections::HashMap;
use std::fs::File;
use std::{collections::LinkedList, num::NonZero};
use tree_sitter::Node;
use tree_sitter::Range;

pub enum Value {
    Play(NodeInstrument, LinkedList<KeyHit>),
    SeqSlice(LinkedList<KeyHit>), // the slice of a sequence which is playing at the global beat
    Instrument(NodeInstrument),
    Source(SourceBox),
    Float(f32),
    FilePath(String),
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
    value_store: &ValueStore,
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
                let Value::SeqSlice(mut _key_hits) =
                    eval(s, doc_body, g_beat, value_store, source_cache)?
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
                match eval(source, doc_body, g_beat, value_store, source_cache)? {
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
                eval(seq_app.left()?, doc_body, g_beat, value_store, source_cache)?,
                eval(
                    seq_app.right()?,
                    doc_body,
                    g_beat,
                    value_store,
                    source_cache,
                )?,
            ) {
                (Value::Instrument(inst), Value::SeqSlice(key_hits)) => {
                    Ok(Value::Play(inst, key_hits))
                }
                _ => Err(node_err!(node, "not a valid sequence application")),
            }
        }
        Term::Float(float) => Ok(Value::Float(float.value(doc_body)?)),
        Term::FilePath(file_path) => {
            // TODO: in future the File value could hold an actual file and use asset manager crate to cache?
            let path = file_path.path(doc_body)?;
            Ok(Value::FilePath(path.to_owned()))
        }
        Term::ExtApp(ext_app) => {
            let name_node = ext_app.name()?;
            let name = name_node.value(doc_body);
            let ext = value_store
                .extension_get(name)
                .ok_or_else(|| node_err!(name_node.node, "extension not defined"))?;
            let caller_value = eval(
                ext_app.caller()?,
                doc_body,
                g_beat,
                value_store,
                source_cache,
            )?;
            let mut arg_values = vec![];
            if let Some(args) = ext_app.args() {
                for arg in args.all() {
                    let arg_value = eval(arg, doc_body, g_beat, value_store, source_cache)?;
                    arg_values.push(arg_value);
                }
            }
            let result =
                ext(caller_value, arg_values).map_err(|e| node_err!(name_node.node, "{:?}", e))?;
            Ok(result)
        }
        Term::FunctionApp(fun_app) => {
            let name_node = fun_app.name()?;
            let name = name_node.value(doc_body);
            if name == "file" {
                let Some(path_node) = fun_app.args().and_then(|a| a.all().pop()) else {
                    return Err(node_err!(name_node.node, "requires FilePath value as argument"));
                };
                let Value::FilePath(path) =
                    eval(path_node, doc_body, g_beat, value_store, source_cache)?
                else {
                    return Err(node_err!(
                        path_node,
                        "argument must be a file path: @./file"
                    ));
                };
                let src = if let Some(source) = source_cache.get(&path) {
                    Buffered::clone(source)
                } else {
                    // TODO: this should check relative to the source file not where the server is running!?!
                    let file = match File::open(&path) {
                        Ok(file) => file,
                        Err(err) => {
                            return Err(node_err!(path_node, "{},\n    for path {}", err, path));
                        }
                    };
                    let source = match Decoder::try_from(file) {
                        Ok(source) => source.buffered(),
                        Err(err) => return Err(NodeError::new(node, err.to_string())),
                    };
                    source_cache.insert(path.to_owned(), Buffered::clone(&source));
                    source
                };
                return Ok(Value::Source(Box::new(Buffered::clone(&src))))
            }
            let fun = value_store
                .function_get(name)
                .ok_or_else(|| node_err!(name_node.node, "function not defined"))?;
            let mut arg_values = vec![];
            if let Some(args) = fun_app.args() {
                for arg in args.all() {
                    let arg_value = eval(arg, doc_body, g_beat, value_store, source_cache)?;
                    arg_values.push(arg_value);
                }
            }
            let result =
                fun(arg_values).map_err(|e| node_err!(name_node.node, "{:?}", e))?;
            Ok(result)
        }
    }
}

use crate::common::node_error::NodeError;
use crate::language::language::{Beat, NodeWrap, Term};
use crate::node_err;
use crate::sound_engine::instrument::{NodeInstrument, SourceBox};
use crate::sound_engine::value_store::ValueStore;
use std::collections::HashMap;
use std::{collections::LinkedList, num::NonZero};
use tree_sitter::Node;
use tree_sitter::Range;

// TODO: implement Display for this for hover information and tests?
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
pub fn eval<'a>( // TODO: always return a value ?? and put runtime errors in array?
    node: Node<'a>,
    doc_body: &'a str,
    g_beat: &u32,
    value_store: &ValueStore,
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
                let Value::SeqSlice(mut _key_hits) = eval(s, doc_body, g_beat, value_store)? else {
                    return Err(node_err!(
                        s,
                        "seq mix contains something that is not a sequence"
                    )); // TODO: if sequence is failing just skip it
                };
                key_hits.append(&mut _key_hits);
            }
            Ok(Value::SeqSlice(key_hits))
        }
        Term::Instrument(inst) => {
            let mut key_source_map = HashMap::new();
            for k in inst.keys() {
                if let Ok(key) = k.key(doc_body)
                    && let Ok(source) = k.source() // TODO: file not found errors are being ignored! could also just query all file paths on start sound engine and see if load is success?
                    && let Ok(Value::Source(path)) = eval(source, doc_body, g_beat, value_store)
                {
                    let _ = key_source_map.insert(key, path);
                }
            }
            Ok(Value::Instrument(NodeInstrument::new(key_source_map)))
        }
        Term::SeqApp(seq_app) => {
            match (
                eval(seq_app.left()?, doc_body, g_beat, value_store)?,
                eval(seq_app.right()?, doc_body, g_beat, value_store)?,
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
            let result = ext_app
                .name()
                .and_then(|name_node| {
                    let name = name_node.value(doc_body);
                    let ext = value_store
                        .extension_get(name)
                        .ok_or_else(|| node_err!(name_node.node, "extension not defined"))?;
                    let mut arg_values = vec![];
                    if let Some(args) = ext_app.args() {
                        for arg in args.all() {
                            let arg_value = eval(arg, doc_body, g_beat, value_store)?;
                            arg_values.push(arg_value);
                        }
                    }
                    let caller_value = eval(ext_app.caller()?, doc_body, g_beat, value_store)?;
                    ext(caller_value, arg_values).map_err(|e| node_err!(name_node.node, "{:?}", e))
                })
                .unwrap_or(eval(ext_app.caller()?, doc_body, g_beat, value_store)?);
            Ok(result)
        }
        Term::FunctionApp(fun_app) => {
            let name_node = fun_app.name()?;
            let name = name_node.value(doc_body);
            let fun = value_store
                .function_get(name)
                .ok_or_else(|| node_err!(name_node.node, "function not defined"))?;
            let mut arg_values = vec![];
            if let Some(args) = fun_app.args() {
                for arg in args.all() {
                    let arg_value = eval(arg, doc_body, g_beat, value_store)?;
                    arg_values.push(arg_value);
                }
            }
            let result = fun(arg_values).map_err(|e| node_err!(name_node.node, "{:?}", e))?;
            Ok(result)
        }
    }
}

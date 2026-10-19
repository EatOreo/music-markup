use crate::common::node_error::NodeError;
use crate::language::language::{Beat, NodeWrap, Term};
use crate::node_err;
use crate::sound_engine::instrument::{Instrument, SourceBox};
use crate::sound_engine::value_store::ValueStore;
use std::collections::HashMap;
use std::{collections::LinkedList, num::NonZero};
use lsp_types::Uri;
use tree_sitter::Node;
use tree_sitter::Range;

#[derive(Clone)]
pub enum Value {
    PlaySources(LinkedList<Play>), // the sources to be played at the global beat and their durations
    SeqSlice(LinkedList<KeyHit>), // the slice of a sequence which is playing at the global beat
    Instrument(Instrument),
    Source(SourceBox),
    Float(f32),
    FilePath(Uri, String),
}

#[derive(Clone)]
pub struct Play {
    pub source: SourceBox,
    pub duration: NonZero<u32>,
    pub document_range: Range, // for highlighting the key while playing sequence
}

#[derive(Clone, Copy)]
pub struct KeyHit {
    pub key: char,
    pub duration: NonZero<u32>,
    pub document_range: Range, // for highlighting the key while playing sequence
}

// The global beat (g_beat) has an effect on evaluation on terms but still all well typed terms should evaluate to a value
// for programs that are ill formed we still try to return something as fallback instead of returning immediately
// when a playtime error occurs. Instead we add the errors to the warnings vector?
// Comments should be placed below in cases where errors do not stop evaluation with reasoning for why
// the fallback behaviour makes sense
pub fn eval<'a>(
    node: Node<'a>,
    doc_body: &'a str,
    g_beat: &u32,
    value_store: &ValueStore,
    warnings: &mut Vec<(Node<'a>, String)>,
    source_file_uri: &Uri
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
                    duration: NonZero::new(dura)
                        .ok_or_else(|| node_err!(beat.node, "beat duration == (/<?) 0"))?,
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
                // FALLBACK! if a sequence of a sequence mix fails to evaluate,
                // we just skip it and add the error as a warning, returning an sequence mix missing that sequence
                if let Err(err) = (|| {
                    let Value::SeqSlice(mut _key_hits) =
                        eval(s, doc_body, g_beat, value_store, warnings, source_file_uri)?
                    else {
                        return Err(node_err!(
                            s,
                            "seq mix contains something that is not a sequence"
                        ));
                    };
                    key_hits.append(&mut _key_hits);
                    Ok(())
                })() {
                    for (node, msg) in err {
                        warnings.push((node, msg));
                    }
                }
            }
            Ok(Value::SeqSlice(key_hits))
        }
        Term::Instrument(inst) => {
            let mut key_source_map = HashMap::new();
            for k in inst.keys() {
                // FALLBACK! if a key of an instrument fails to evaluate, we just skip it and add the error as a warning,
                // returning an instrument missing that key
                if let Err(err) = (|| {
                    let key = k.key(doc_body)?;
                    let source = k.source()?;
                    if let Value::Source(source) =
                        eval(source, doc_body, g_beat, value_store, warnings, source_file_uri)?
                    {
                        match key_source_map.entry(key) {
                            std::collections::hash_map::Entry::Occupied(_) => {
                                return Err(node_err!(
                                    k.node,
                                    "key {} is already mapped to a Source",
                                    key
                                ));
                            }
                            std::collections::hash_map::Entry::Vacant(vacant_entry) => {
                                vacant_entry.insert(source);
                            }
                        }
                    }
                    Ok::<(), NodeError<'a>>(())
                })() {
                    for (node, msg) in err {
                        warnings.push((node, msg));
                    }
                }
            }
            Ok(Value::Instrument(Instrument::new(key_source_map)))
        }
        Term::SeqApp(seq_app) => {
            match (
                eval(seq_app.left()?, doc_body, g_beat, value_store, warnings, source_file_uri)?,
                eval(seq_app.right()?, doc_body, g_beat, value_store, warnings, source_file_uri)?,
            ) {
                (Value::Instrument(inst), Value::SeqSlice(key_hits)) => {
                    Ok(Value::PlaySources(key_hits.into_iter().map(|h| Play {
                        source: inst.play_key(&h.key),
                        duration: h.duration,
                        document_range: h.document_range,
                    }).collect()))
                }
                _ => Err(node_err!(node, "not a valid sequence application")),
            }
        }
        Term::Float(float) => Ok(Value::Float(float.value(doc_body)?)),
        Term::FilePath(file_path) => {
            let path = file_path.path(doc_body)?;
            Ok(Value::FilePath(source_file_uri.clone(), path.to_owned()))
        }
        Term::ExtApp(ext_app) => {
            let caller_value = eval(ext_app.caller()?, doc_body, g_beat, value_store, warnings, source_file_uri)?;
            match ext_app.name().and_then(|name_node| {
                let name = name_node.value(doc_body);
                let ext = value_store
                    .extension_get(name)
                    .ok_or_else(|| node_err!(name_node.node, "extension not defined"))?;
                let mut arg_values = vec![];
                if let Some(args) = ext_app.args() {
                    for arg in args.all() {
                        let arg_value = eval(arg, doc_body, g_beat, value_store, warnings, source_file_uri)?;
                        arg_values.push(arg_value);
                    }
                }
                ext(caller_value.clone(), arg_values)
                    .map_err(|e| node_err!(name_node.node, "{}", e))
            }) {
                Ok(result) => Ok(result),
                Err(err) => {
                    // FALLBACK! if an extension method fails to evaluate, we return the value of the caller
                    // (which in turn might fail) this is especially so partial sounds are still produced when chaining
                    // extension methods that produce Sources in instrument keys.
                    // this also has as consequence that we always clone the value to keep it as backup to return
                    for (node, msg) in err {
                        warnings.push((node, msg));
                    }
                    Ok(caller_value)
                }
            }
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
                    let arg_value = eval(arg, doc_body, g_beat, value_store, warnings, source_file_uri)?;
                    arg_values.push(arg_value);
                }
            }
            let result = fun(arg_values).map_err(|e| node_err!(name_node.node, "{}", e))?;
            Ok(result)
        }
    }
}

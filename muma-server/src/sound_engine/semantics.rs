use crate::common::node_error::NodeError;
use crate::language::language::{Beat, NodeWrap, Term};
use crate::node_err;
use crate::sound_engine::instrument::{Instrument, SourceBox};
use crate::sound_engine::value_store::ValueStore;
use lsp_types::Uri;
use std::collections::HashMap;
use std::{collections::LinkedList, num::NonZero};
use tree_sitter::Node;
use tree_sitter::Range;

#[derive(Clone)]
pub enum Value {
    PlaySources(LinkedList<Play>), // the sources to be played at the global beat and their durations
    SeqSlice(LinkedList<KeyHit>),  // the slice of a sequence which is playing at the global beat
    Instrument(Instrument),
    Source(SourceBox),
    Float(f32),
    FilePath(Uri, String),
    /// carries the amount of beats of the overshot sequence as argument,
    /// so if you overshoot `[x_ | x |x x]` the arg is 9
    SeqOvershoot(u32),
    /// the evaled term is a Playable but g_beat has passed all sounds
    PlayOvershoot,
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
    source_file_uri: &Uri,
) -> Result<Value, NodeError<'a>> {
    match Term::try_from(node)? {
        Term::Sequence(seq) => {
            let first_bar = seq
                .bar(0)
                .ok_or_else(|| node_err!(node, "sequence has no bars"))?;
            let sig = u32::try_from(first_bar.beats().len())
                .map_err(|e| NodeError::new(node, e.to_string()))?;
            if sig == 0 {
                return Err(node_err!(
                    first_bar.node,
                    "first bar is empty, time signature can not be 0"
                ));
            }
            let bar_index = g_beat / sig;
            let beat_index = g_beat % sig;
            let Some(bar) = seq.bar(bar_index) else {
                return Ok(Value::SeqOvershoot(
                    u32::try_from(seq.bars().len())
                        .map_err(|e| NodeError::new(node, e.to_string()))?
                        * sig,
                ));
            };
            let beat = bar.beat(beat_index).ok_or_else(|| {
                node_err!(
                    node,
                    "error getting beat at bar {bar_index} beat {beat_index}"
                )
            })?;

            if let Beat::Hit(key) = beat.hit(doc_body)? {
                let mut dura = 1;
                let mut at = beat.node;
                loop {
                    if dura + beat_index > sig {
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
            let mut seq_count = 0;
            let mut empties = 0;
            let mut longest_empty = 0;
            for s in seq_mix.seqs() {
                seq_count += 1;
                // FALLBACK! if a sequence of a sequence mix fails to evaluate,
                // we just skip it and add the error as a warning, returning a sequence mix missing that sequence
                if let Err(err) = (|| {
                    match eval(s, doc_body, g_beat, value_store, warnings, source_file_uri)? {
                        Value::SeqSlice(mut slice_hits) => key_hits.append(&mut slice_hits),
                        Value::SeqOvershoot(beat) => {
                            empties += 1;
                            longest_empty = longest_empty.max(beat)
                        }
                        _ => {
                            return Err(node_err!(
                                s,
                                "seq mix contains something that is not a sequence"
                            ));
                        }
                    };
                    Ok(())
                })() {
                    for (node, msg) in err {
                        warnings.push((node, msg));
                    }
                }
            }
            if seq_count == empties {
                Ok(Value::SeqOvershoot(longest_empty))
            } else {
                Ok(Value::SeqSlice(key_hits))
            }
        }
        Term::Instrument(inst) => {
            let mut key_source_map = HashMap::new();
            for k in inst.keys() {
                // FALLBACK! if a key of an instrument fails to evaluate, we just skip it and add the error as a warning,
                // returning an instrument missing that key
                if let Err(err) = (|| {
                    let key = k.key(doc_body)?;
                    let source = k.source()?;
                    if let Value::Source(source) = eval(
                        source,
                        doc_body,
                        g_beat,
                        value_store,
                        warnings,
                        source_file_uri,
                    )? {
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
                eval(
                    seq_app.left()?,
                    doc_body,
                    g_beat,
                    value_store,
                    warnings,
                    source_file_uri,
                )?,
                eval(
                    seq_app.right()?,
                    doc_body,
                    g_beat,
                    value_store,
                    warnings,
                    source_file_uri,
                )?,
            ) {
                (Value::Instrument(inst), Value::SeqSlice(key_hits)) => Ok(Value::PlaySources(
                    key_hits
                        .into_iter()
                        .map(|h| Play {
                            source: inst.play_key(&h.key),
                            duration: h.duration,
                            document_range: h.document_range,
                        })
                        .collect(),
                )),
                (Value::Instrument(_), Value::SeqOvershoot(_)) => Ok(Value::PlayOvershoot),
                _ => Err(node_err!(node, "not a valid sequence application")),
            }
        }
        Term::Float(float) => Ok(Value::Float(float.value(doc_body)?)),
        Term::FilePath(file_path) => {
            let path = file_path.path(doc_body)?;
            Ok(Value::FilePath(source_file_uri.clone(), path.to_owned()))
        }
        Term::ExtApp(ext_app) => {
            let caller_value = eval(
                ext_app.caller()?,
                doc_body,
                g_beat,
                value_store,
                warnings,
                source_file_uri,
            )?;
            match ext_app.name().and_then(|name_node| {
                let name = name_node.value(doc_body);
                let ext = value_store
                    .extension_get(name)
                    .ok_or_else(|| node_err!(name_node.node, "extension not defined"))?;
                let mut arg_values = vec![];
                if let Some(args) = ext_app.args() {
                    for arg in args.all() {
                        let arg_value = eval(
                            arg,
                            doc_body,
                            g_beat,
                            value_store,
                            warnings,
                            source_file_uri,
                        )?;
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
                    let arg_value = eval(
                        arg,
                        doc_body,
                        g_beat,
                        value_store,
                        warnings,
                        source_file_uri,
                    )?;
                    arg_values.push(arg_value);
                }
            }
            let result = fun(arg_values).map_err(|e| node_err!(name_node.node, "{}", e))?;
            Ok(result)
        }
        Term::PlusOp(plus) => {
            let left = plus.left()?;
            let right = plus.right()?;
            match eval(
                left,
                doc_body,
                g_beat,
                value_store,
                warnings,
                source_file_uri,
            )? {
                Value::SeqOvershoot(left_len) => match eval(
                    right,
                    doc_body,
                    &(g_beat - left_len),
                    value_store,
                    warnings,
                    source_file_uri,
                ) {
                    Ok(Value::SeqOvershoot(right_len)) => Ok(Value::SeqOvershoot(left_len + right_len)),
                    right => right
                },
                Value::Float(left_float) => {
                    match eval(
                        right,
                        doc_body,
                        g_beat,
                        value_store,
                        warnings,
                        source_file_uri,
                    )? {
                        Value::Float(right_float) => Ok(Value::Float(left_float + right_float)),
                        _ => Err(node_err!(
                            right,
                            "trying to add something that is not a Float value to a Float value"
                        )),
                    }
                }
                non_empty_value => Ok(non_empty_value),
            }
        }
        Term::MultOp(mult) => {
            let left = mult.left()?;
            let right = mult.right()?;
            match (
                eval(
                    left,
                    doc_body,
                    g_beat,
                    value_store,
                    warnings,
                    source_file_uri,
                )?,
                eval(
                    right,
                    doc_body,
                    g_beat,
                    value_store,
                    warnings,
                    source_file_uri,
                )?,
            ) {
                (Value::SeqSlice(hits), Value::Float(_))
                | (Value::Float(_), Value::SeqSlice(hits)) => Ok(Value::SeqSlice(hits)),
                (l @ Value::SeqOvershoot(seq_len), Value::Float(factor))
                | (l @ Value::Float(factor), Value::SeqOvershoot(seq_len)) => {
                    let multi_len = seq_len * (factor as u32);
                    if multi_len <= *g_beat { 
                        Ok(Value::SeqOvershoot(multi_len))
                    } else {
                        // eval the sequence with g_beat adjusted
                        if matches!(l, Value::SeqOvershoot(_)) {
                            eval(left, doc_body, &(g_beat % seq_len), value_store, warnings, source_file_uri)
                        }
                        else {
                            eval(right, doc_body, &(g_beat % seq_len), value_store, warnings, source_file_uri)
                        }
                    }
                }
                (Value::Float(left_val), Value::Float(right_val)) => Ok(Value::Float(left_val * right_val)),
                // this is a FALLBACK, if the * operation is not well formed just eval to the left side
                (non_empty_value, _) => Ok(non_empty_value),
            }
        }
    }
}

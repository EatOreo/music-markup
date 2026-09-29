use crate::common::node_error::NodeError;
use crate::language::language::{self, Beat, ExtName, NodeWrap, Term};
use crate::node_err;
use rpds::HashTrieSet;
use tree_sitter::Node;

pub enum Type {
    Sequence(u32, HashTrieSet<char>),
    Instrument(HashTrieSet<char>),
    Playable,
    Source,
    Float,
}

impl ToString for Type {
    fn to_string(&self) -> String {
        match self {
            Type::Sequence(sig, keys) => {
                let mut keys = keys.iter().map(|key| key.to_string()).collect::<Vec<_>>();
                keys.sort();
                let keys = keys.join(" ");
                let s = format!("Sequence {sig}/4, keys: {keys}");
                s
            }
            Type::Instrument(keys) => {
                let mut keys = keys.iter().map(|key| key.to_string()).collect::<Vec<_>>();
                keys.sort();
                let keys = keys.join(" ");
                let s = format!("Instrument, keys: {keys}");
                s
            }
            Type::Playable => "Playable".to_owned(),
            Type::Source => "Source".to_owned(),
            Type::Float => "Float".to_owned(),
        }
    }
}

pub fn types<'a>(node: Node<'a>, doc_body: &str) -> Result<Type, NodeError<'a>> {
    match Term::try_from(node)? {
        Term::Sequence(seq) => {
            let bar = seq
                .bar(0)
                .ok_or_else(|| node_err!(node, "sequence has no bars"))?;
            let sig = u32::try_from(bar.beats().len())
                .map_err(|e| NodeError::new(node, e.to_string()))?;
            let mut keys = HashTrieSet::new();
            for bar in seq.bars() {
                let beats = bar.beats();
                let _sig =
                    u32::try_from(beats.len()).map_err(|e| NodeError::new(node, e.to_string()))?;
                if _sig == sig {
                    for beat in beats {
                        match beat.hit(&doc_body)? {
                            Beat::Hit(key) => keys = keys.insert(key),
                            Beat::Pause => (),
                            Beat::Sustain => {
                                if beat
                                    .node
                                    .prev_sibling()
                                    .map(NodeWrap::<'a, Beat>::new)
                                    .take_if(|s| {
                                        matches!(
                                            s.hit(doc_body),
                                            Ok(Beat::Hit(_)) | Ok(Beat::Sustain)
                                        )
                                    })
                                    .is_none()
                                {
                                    return Err(node_err!(
                                        beat.node,
                                        "sustain can only be immediatly after key hit or other sustain",
                                    ));
                                }
                            }
                        }
                    }
                } else {
                    return Err(node_err!(
                        bar.node,
                        "should have time signature {sig}/4, has {_sig}/4",
                    ));
                }
            }
            Ok(Type::Sequence(sig, keys))
        }
        Term::SeqMix(seq_mix) => {
            let seqs = seq_mix.seqs();
            let first_seq = *seqs
                .get(0)
                .ok_or_else(|| node_err!(seq_mix.node, "sequence mix is empty"))?;
            if let Type::Sequence(sig, mut keys) = types(first_seq, doc_body)? {
                for s in seqs.iter().skip(1) {
                    if let Type::Sequence(_sig, _keys) = types(*s, doc_body)? {
                        if _sig != sig {
                            return Err(node_err!(*s, "time signature should be {sig}/4"));
                        }
                        keys = _keys.iter().fold(keys, |keys, k| keys.insert(*k));
                    } else {
                        return Err(node_err!(*s, "should by type Sequence"));
                    }
                }
                return Ok(Type::Sequence(sig, keys));
            }
            Err(node_err!(first_seq, "should by type Sequence"))
        }
        Term::Instrument(inst) => {
            let mut keys = HashTrieSet::new();
            for k in inst.keys() {
                let key = k.key(doc_body)?;
                if keys.contains(&key) {
                    let key_node = k.key_node()?;
                    return Err(node_err!(key_node, "key can only be defined once"));
                }
                keys.insert_mut(key);
                let source = k.source()?;
                if !matches!(types(source, doc_body)?, Type::Source) {
                    return Err(node_err!(source, "instrument key must map to term of type Source"));
                }
            }
            Ok(Type::Instrument(keys))
        }
        Term::SeqApp(seq_app) => {
            let inst = seq_app.left()?;
            if let Type::Instrument(inst_keys) = types(inst, doc_body)? {
                let seq = seq_app.right()?;
                if let Type::Sequence(_, seq_keys) = types(seq, doc_body)? {
                    if seq_keys.is_subset(&inst_keys) {
                        return Ok(Type::Playable);
                    } else {
                        let sequence_key_error_search =
                            |seq: &NodeWrap<'a, language::Sequence>,
                             errors: &mut Vec<NodeError<'a>>| {
                                for b in seq.bars().iter().flat_map(|b| b.beats()) {
                                    if let Ok(Beat::Hit(hit)) = b.hit(doc_body)
                                        && !inst_keys.contains(&hit)
                                    {
                                        errors.push(node_err!(
                                            b.node,
                                            "the instrument does not have this key",
                                        ));
                                    }
                                }
                            };
                        match Term::try_from(seq)? {
                            Term::Sequence(seq) => {
                                let mut errors = vec![];
                                sequence_key_error_search(&seq, &mut errors);
                                return Err(NodeError::try_from(errors).unwrap_or_else(|e| {
                                    node_err!(
                                        seq.node,
                                        "SHOULD NEVER HAPPEN because subset check earlier, {}",
                                        e
                                    )
                                }));
                            }
                            Term::SeqMix(seq_mix) => {
                                let mut errors = vec![];
                                for seq in seq_mix.seqs() {
                                    if let Term::Sequence(seq) = Term::try_from(seq)? {
                                        sequence_key_error_search(&seq, &mut errors)
                                    }
                                }
                                return Err(NodeError::try_from(errors).unwrap_or_else(|e| {
                                    node_err!(
                                        seq_mix.node,
                                        "SHOULD NEVER HAPPEN because subset check earlier, {}",
                                        e
                                    )
                                }));
                            }
                            _ => {
                                return Err(node_err!(
                                    seq,
                                    "sequence uses keys that are not defined in the instrument"
                                ));
                            }
                        }
                    }
                } else {
                    return Err(node_err!(
                        seq,
                        "only type Sequence can be played on instrument",
                    ));
                }
            } else {
                return Err(node_err!(
                    inst,
                    "sequence can only be applied to type Instrument"
                ));
            }
        }
        Term::File(_) => Ok(Type::Source),
        Term::Sine(sine) => {
            let freq = sine.frequency()?;
            match types(freq, doc_body)? {
                Type::Float => Ok(Type::Source),
                _ => Err(node_err!(freq, "sine constructor takes argument of type Float"))
            }
        },
        Term::Float(_) => Ok(Type::Float),
        Term::ExtApp(ext_app) => {
            match types(ext_app.caller()?, doc_body)? {
                Type::Source => {
                    match ext_app.name(doc_body)? {
                        ExtName::Amplify | ExtName::SkipSecs=> {
                            let args = ext_app.args().ok_or_else(|| node_err!(node, "arguments empty"))?;
                            let first_arg = args.at(0).ok_or_else(|| node_err!(args.node, "missing first argument"))?;
                            if !matches!(types(first_arg, doc_body)?, Type::Float) {
                                return Err(node_err!(first_arg, "argument must be of type Float"))
                            }
                            if args.all().len() != 1 {
                                return Err(node_err!(args.node, "extension takes exactly 1 argument"))
                            }
                            Ok(Type::Source)
                        },
                        ExtName::Reverb => {
                            let args = ext_app.args().ok_or_else(|| node_err!(node, "arguments empty"))?;
                            let first_arg = args.at(0).ok_or_else(|| node_err!(args.node, "missing first argument"))?;
                            if !matches!(types(first_arg, doc_body)?, Type::Float) {
                                return Err(node_err!(first_arg, "argument must be of type Float"))
                            }
                            let second_arg = args.at(0).ok_or_else(|| node_err!(args.node, "missing first argument"))?;
                            if !matches!(types(second_arg, doc_body)?, Type::Float) {
                                return Err(node_err!(second_arg, "argument must be of type Float"))
                            }
                            if args.all().len() != 2 {
                                return Err(node_err!(args.node, "extension takes exactly 2 arguments"))
                            }
                            Ok(Type::Source)
                        },
                    }
                },
                other => return Err(node_err!(node, "not defined for type {}", other.to_string()))
            }
        },
    }
}

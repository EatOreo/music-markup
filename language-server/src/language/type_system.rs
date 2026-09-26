use crate::language::language::{self, NodeWrap, Term};
use crate::language::type_system::Type::Sequence;
use rpds::HashTrieSet;
use tree_sitter::Node;

pub enum Type {
    Sequence(u32, HashTrieSet<char>),
    Instrument(HashTrieSet<char>),
    Playable,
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
        }
    }
}

pub fn types<'a>(
    node: Node<'a>,
    errors: &mut Vec<(Node<'a>, String)>,
    doc_body: &str,
) -> Option<Type> { // TODO: in most cases only one error is added to the array and we return immediatly, why not just return a Result instead of Option?
    match Term::from(node) {
        Term::Sequence(seq) => {
            let bars = seq.bars();
            let sig: u32 = bars.get(0)?.beats().len().try_into().ok()?;
            let mut keys = HashTrieSet::new();
            for bar in bars {
                let beats = bar.beats();
                let _sig: u32 = beats.len().try_into().ok()?;
                if _sig == sig {
                    for beat in beats {
                        if let Some(key) = beat.hit(&doc_body) {
                            keys = keys.insert(key);
                        }
                    }
                } else {
                    errors.push((
                        bar.node,
                        format!("should have time signature {sig}/4, has {_sig}/4"),
                    ));
                    return None;
                }
            }
            Some(Type::Sequence(sig, keys))
        }
        Term::Instrument(inst) => {
            let mut keys = HashTrieSet::new();
            for k in inst.keys() {
                let key = k.key(doc_body);
                if keys.contains(&key) {
                    errors.push((k.key_node(), "key can only be defined once".to_owned()));
                    return None;
                }
                keys.insert_mut(k.key(doc_body));
            }
            Some(Type::Instrument(keys))
        }
        Term::SeqApp(seq_app) => {
            let inst = seq_app.left();
            if let Type::Instrument(inst_keys) = types(inst, errors, doc_body)? {
                let seq = seq_app.right();
                if let Type::Sequence(_, seq_keys) = types(seq, errors, doc_body)? {
                    if seq_keys.is_subset(&inst_keys) {
                        return Some(Type::Playable);
                    } else {
                        let mut sequence_key_error_search =
                            |seq: NodeWrap<'a, language::Sequence>| {
                                for b in seq.bars().iter().flat_map(|b| b.beats()) {
                                    if let Some(hit) = b.hit(doc_body)
                                        && !inst_keys.contains(&hit)
                                    {
                                        errors.push((
                                            b.node,
                                            "the instrument does not have this key".to_owned(),
                                        ));
                                    }
                                }
                            };
                        match Term::from(seq) {
                            Term::Sequence(seq) => sequence_key_error_search(seq),
                            Term::SeqMix(seq_mix) => {
                                for seq in seq_mix.seqs() {
                                    if let Term::Sequence(seq) = Term::from(seq) {
                                        sequence_key_error_search(seq)
                                    }
                                }
                            }
                            _ => {
                                errors.push((
                                    seq,
                                    "sequence uses keys that are not defined in the instrument"
                                        .to_owned(),
                                ));
                            }
                        }
                    }
                } else {
                    errors.push((
                        seq,
                        "only type Sequence can be played on instrument".to_owned(),
                    ));
                }
            } else {
                errors.push((
                    inst,
                    "sequence can only be applied to type Instrument".to_owned(),
                ));
            }
            None
        }
        Term::SeqMix(seq_mix) => {
            let seqs = seq_mix.seqs();
            if let Type::Sequence(sig, mut keys) = types(*seqs.get(0)?, errors, doc_body)? {
                for s in seqs.iter().skip(1) {
                    if let Type::Sequence(_sig, _keys) = types(*s, errors, doc_body)? {
                        if _sig != sig {
                            errors.push((*s, format!("time signature should be {sig}/4")));
                            return None;
                        }
                        keys = _keys.iter().fold(keys, |keys, k| keys.insert(*k));
                    } else {
                        errors.push((*s, "should by type Sequence".to_owned()));
                        return None;
                    }
                }
                return Some(Sequence(sig, keys));
            } else {
                errors.push((*seqs.get(0)?, "should by type Sequence".to_owned()));
            }
            None
        }
        Term::Unimplemented(err) => {
            errors.push((node, format!("{err}")));
            None
        }
    }
}

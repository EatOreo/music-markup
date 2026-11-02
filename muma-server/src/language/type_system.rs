use crate::common::node_error::NodeError;
use crate::language::language::{self, Beat, NodeWrap, Term};
use crate::language::type_context::TypeContext;
use crate::node_err;
use archery::ArcK;
use rpds::HashTrieSet;
use std::fmt::Display;
use std::num::NonZero;
use tree_sitter::Node;

#[derive(PartialEq, Debug, Clone)]
pub enum Type {
    /// time signature x/4, len (x bars), used keys
    Sequence(Sig, NonZero<u32>, HashTrieSet<char, ArcK>),
    Instrument(HashTrieSet<char, ArcK>),
    /// time signature x/4, len (x bars)
    Playable(Sig, NonZero<u32>),
    Source,
    Float,
    /// if value can be determined statically the type carries it
    ConstFloat(f32),
    FilePath,
}

impl Type {
    /// if a functions accepts the super_type does it then accept self?
    fn subtypes(&self, super_type: &Self) -> bool {
        if self == super_type {
            return true;
        }
        match (self, super_type) {
            (Type::ConstFloat(_), Type::Float) => true,
            // TODO: subtype for sequences and instruments
            _ => false,
        }
    }
}

/// time signature in fourths, Sig(x) -> x/4
#[derive(PartialEq, Debug, Clone, Copy)]
pub struct Sig(pub NonZero<u32>);

impl Display for Sig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/4", self.0)
    }
}

impl Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Type::Sequence(sig, len, keys) => {
                let mut keys = keys.iter().map(|key| key.to_string()).collect::<Vec<_>>();
                keys.sort();
                let keys = keys.join(" ");
                write!(f, "Sequence<{len} bars of {sig}, keys{{{keys}}}>")
            }
            Type::Instrument(keys) => {
                let mut keys = keys.iter().map(|key| key.to_string()).collect::<Vec<_>>();
                keys.sort();
                let keys = keys.join(" ");
                write!(f, "Instrument<keys{{{keys}}}>")
            }
            Type::Playable(sig, len) => write!(f, "Playable<{len} bars of {sig}>"),
            Type::Source => write!(f, "Source"),
            Type::Float => write!(f, "Float"),
            Type::ConstFloat(float) => write!(f, "Constant Float {float}"),
            Type::FilePath => write!(f, "FilePath"),
        }
    }
}

pub fn types<'a>(node: Node<'a>, doc_body: &str, ctx: &TypeContext) -> Result<Type, NodeError<'a>> {
    match Term::try_from(node)? {
        Term::Sequence(seq) => {
            let bar = seq
                .bar(0)
                .ok_or_else(|| node_err!(seq.node, "sequence has no bars"))?;
            let sig = NonZero::new(
                u32::try_from(bar.beats().len())
                    .map_err(|e| NodeError::new(seq.node, e.to_string()))?,
            )
            .ok_or_else(|| node_err!(seq.node, "time signature must be > 0"))?;
            let mut keys = HashTrieSet::new_with_hasher_with_ptr_kind(Default::default());
            let mut len = 0;
            for bar in seq.bars() {
                len += 1;
                let beats = bar.beats();
                let _sig = NonZero::new(
                    u32::try_from(beats.len())
                        .map_err(|e| NodeError::new(seq.node, e.to_string()))?,
                )
                .ok_or_else(|| node_err!(seq.node, "time signature must be > 0"))?;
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
            Ok(Type::Sequence(
                Sig(sig),
                len.try_into()
                    .map_err(|e| node_err!(seq.node, "invalid amount of bars: {}, {}", len, e))?,
                keys,
            ))
        }
        Term::SeqMix(seq_mix) => {
            let seqs = seq_mix.seqs();
            let first_seq = *seqs
                .get(0)
                .ok_or_else(|| node_err!(seq_mix.node, "sequence mix is empty"))?;
            if let Type::Sequence(first_sig, first_len, mut keys) = types(first_seq, doc_body, ctx)?
            {
                for s in seqs.iter().skip(1) {
                    if let Type::Sequence(sig, len, _keys) = types(*s, doc_body, ctx)? {
                        if sig != first_sig {
                            return Err(node_err!(*s, "time signature should be {first_sig}/4"));
                        }
                        if len != first_len {
                            return Err(node_err!(*s, "should have {first_len} bars, has {len}"));
                        }
                        keys = _keys.iter().fold(keys, |keys, k| keys.insert(*k));
                    } else {
                        return Err(node_err!(*s, "should by type Sequence"));
                    }
                }
                return Ok(Type::Sequence(first_sig, first_len, keys));
            }
            Err(node_err!(first_seq, "should by type Sequence"))
        }
        Term::Instrument(inst) => {
            let mut keys = HashTrieSet::new_with_hasher_with_ptr_kind(Default::default());
            for k in inst.keys() {
                let key = k.key(doc_body)?;
                if keys.contains(&key) {
                    let key_node = k.key_node()?;
                    return Err(node_err!(key_node, "key can only be defined once"));
                }
                keys.insert_mut(key);
                let source = k.source()?;
                if !matches!(types(source, doc_body, ctx)?, Type::Source) {
                    return Err(node_err!(
                        source,
                        "instrument key must map to term of type Source"
                    ));
                }
            }
            Ok(Type::Instrument(keys))
        }
        Term::SeqApp(seq_app) => {
            let inst = seq_app.left()?;
            if let Type::Instrument(inst_keys) = types(inst, doc_body, ctx)? {
                let seq = seq_app.right()?;
                if let Type::Sequence(sig, len, seq_keys) = types(seq, doc_body, ctx)? {
                    if seq_keys.is_subset(&inst_keys) {
                        return Ok(Type::Playable(sig, len));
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
        Term::Float(float) => Ok(Type::ConstFloat(float.value(doc_body)?)),
        Term::FilePath(_) => Ok(Type::FilePath),
        Term::ExtApp(ext_app) => {
            let name_node = ext_app.name()?;
            let name = name_node.value(doc_body);
            let sig = ctx.extension_get(name).ok_or_else(|| {
                node_err!(
                    name_node.node,
                    "extension function not defined: \".{name}\""
                )
            })?;
            let caller_node = ext_app.caller()?;
            let caller_type = types(caller_node, doc_body, ctx)?;
            if !caller_type.subtypes(&sig.caller) {
                return Err(node_err!(
                    caller_node,
                    "extension \".{}\" is not defined for type {}, but for {}",
                    name,
                    caller_type,
                    sig.caller
                ));
            }
            if !sig.args.is_empty() {
                let args = ext_app
                    .args()
                    .ok_or_else(|| node_err!(name_node.node, "arguments missing"))?
                    .all();
                let mut i = 0;
                while let Some(arg) = args.get(i) {
                    let expected_type = sig
                        .args
                        .get(i)
                        .map(|(_, t)| t)
                        .ok_or_else(|| node_err!(*arg, "too many arguments"))?;
                    let arg_type = types(*arg, doc_body, ctx)?;
                    if !arg_type.subtypes(*&expected_type) {
                        return Err(node_err!(
                            *arg,
                            "requires argument of type {}",
                            expected_type
                        ));
                    }
                    i += 1;
                }
                if let Some((_, missing_arg)) = sig.args.get(i) {
                    return Err(node_err!(
                        name_node.node,
                        "missing argument of type {}",
                        missing_arg
                    ));
                }
            } else {
                if ext_app.args().is_some() {
                    return Err(node_err!(
                        name_node.node,
                        "to many arguments given, the extension requires zero"
                    ));
                }
            }
            Ok(sig.returns.clone())
        }
        Term::FunctionApp(fun_app) => {
            let name_node = fun_app.name()?;
            let name = name_node.value(doc_body);
            let sig = ctx
                .function_get(name)
                .ok_or_else(|| node_err!(name_node.node, "function not defined: \"{name}\""))?;
            if !sig.args.is_empty() {
                let args = fun_app
                    .args()
                    .ok_or_else(|| node_err!(name_node.node, "arguments missing"))?
                    .all();
                let mut i = 0;
                while let Some(arg) = args.get(i) {
                    let expected_type = sig
                        .args
                        .get(i)
                        .map(|(_, t)| t)
                        .ok_or_else(|| node_err!(*arg, "too many arguments"))?;
                    let arg_type = types(*arg, doc_body, ctx)?;
                    if !arg_type.subtypes(*&expected_type) {
                        return Err(node_err!(
                            *arg,
                            "requires argument of type {}",
                            expected_type
                        ));
                    }
                    i += 1;
                }
                if let Some((_, missing_arg)) = sig.args.get(i) {
                    return Err(node_err!(
                        name_node.node,
                        "missing argument of type {}",
                        missing_arg
                    ));
                }
            } else {
                if fun_app.args().is_some() {
                    return Err(node_err!(
                        name_node.node,
                        "to many arguments given, the extension requires zero"
                    ));
                }
            }
            Ok(sig.returns.clone())
        }
        Term::PlusOp(plus) => {
            let left = plus.left()?;
            let right = plus.right()?;
            match types(left, doc_body, ctx)? {
                Type::Sequence(left_sig, left_len, left_keys) => {
                    let Type::Sequence(right_sig, right_len, right_keys) =
                        types(right, doc_body, ctx)?
                    else {
                        return Err(node_err!(
                            right,
                            "can only append term of type Sequence to Sequence"
                        ));
                    };
                    if left_sig != right_sig {
                        return Err(NodeError::new(
                            right,
                            format!(
                                "trying to combine a sequence of signature {} to left side with {}",
                                right_sig, left_sig
                            ),
                        ));
                    }
                    let len = left_len.checked_add(right_len.get()).ok_or_else(|| {
                        node_err!(plus.node, "sequence length overflow! sequences too long")
                    })?;
                    Ok(Type::Sequence(
                        left_sig,
                        len.try_into().map_err(|e| {
                            node_err!(plus.node, "invalid amount of bars: {}, {}", len, e)
                        })?,
                        right_keys.iter().fold(left_keys, |keys, k| keys.insert(*k)),
                    ))
                }
                Type::Float => {
                    if types(right, doc_body, ctx)?.subtypes(&Type::Float) {
                        Ok(Type::Float)
                    } else {
                        Err(node_err!(right, "can only add term of type Float to Float"))
                    }
                }
                Type::ConstFloat(left_val) => match types(right, doc_body, ctx)? {
                    Type::ConstFloat(right_val) => Ok(Type::ConstFloat(left_val + right_val)),
                    r if r.subtypes(&Type::Float) => Ok(Type::Float),
                    _ => Err(node_err!(right, "can only add term of type Float to Float")),
                },
                _ => Err(node_err!(
                    left,
                    "left side of \"+\" operator must be of type Sequence or Float"
                )),
            }
        }
        Term::MultOp(mult) => {
            let left = mult.left()?;
            let right = mult.right()?;
            match (types(left, doc_body, ctx)?, types(right, doc_body, ctx)?) {
                (Type::Sequence(sig, len, keys), Type::ConstFloat(val))
                | (Type::ConstFloat(val), Type::Sequence(sig, len, keys)) => Ok(Type::Sequence(
                    sig,
                    len.checked_mul(NonZero::new(val as u32).ok_or_else(|| {
                        node_err!(
                            mult.node,
                            "({} >= 1) == false, sequence length cannot be 0",
                            val
                        )
                    })?)
                    .ok_or_else(|| {
                        node_err!(mult.node, "sequence length overflow! factor too large")
                    })?,
                    keys,
                )),
                (Type::Sequence(_, _, _), Type::Float) => Err(node_err!(
                    right,
                    "must be able to determine factor statically to multiply sequence"
                )),
                (Type::Float, Type::Sequence(_, _, _)) => Err(node_err!(
                    left,
                    "must be able to determine factor statically to multiply sequence"
                )),
                (Type::ConstFloat(left_val), Type::ConstFloat(right_val)) => {
                    Ok(Type::ConstFloat(left_val * right_val))
                }
                (l, r) if l.subtypes(&Type::Float) && r.subtypes(&Type::Float) => Ok(Type::Float),
                _ => Err(node_err!(
                    mult.node,
                    "\"*\" must applied to Sequence and Float or two Floats"
                )),
            }
        }
    }
}

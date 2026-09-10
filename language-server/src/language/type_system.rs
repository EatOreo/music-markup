use crate::language::Term;
use rpds::{HashTrieSet};
use tree_sitter::Node;

pub enum Type {
    Sequence(u32, HashTrieSet<char>),
    _Broken
}

impl ToString for Type {
    fn to_string(&self) -> String {
        match self {
            Type::Sequence(sig, keys) => {
                let keys = keys
                    .iter()
                    .map(|key| key.to_string())
                    .collect::<Vec<_>>().join(",");
                let s = format!("Sequence {sig}/4, keys: {keys}");
                s
            },
            Type::_Broken => format!("BROKEN DELETE IN FUTURE"),
        }
    }
}

pub fn types<'a>(
    node: Node<'a>,
    errors: &mut Vec<(Node<'a>, String)>,
    doc_body: &str,
) -> Option<Type> {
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
        Term::Unimplemented(err) => {
            errors.push((node, format!("{err}")));
            None
        }
    }
}

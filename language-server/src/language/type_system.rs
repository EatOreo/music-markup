use crate::language::Term;
use tree_sitter::Node;

pub enum Type {
    Sequence(u32),
    _Broken
}

impl ToString for Type {
    fn to_string(&self) -> String {
        match self {
            Type::Sequence(sig) => format!("Sequence {sig}/4"),
            Type::_Broken => format!("BROKEN DELETE IN FUTURE"),
        }
    }
}

pub fn types<'a>(
    node: Node<'a>,
    errors: &mut Vec<(Node<'a>, String)>,
    _doc_body: &str,
) -> Option<Type> {
    match Term::from(node) {
        Term::Sequence(seq) => {
            let bars = seq.bars();
            let sig: u32 = bars.get(0)?.beats().len().try_into().ok()?;
            for b in bars {
                let _sig: u32 = b.beats().len().try_into().ok()?;
                if _sig == sig {
                    continue;
                } else {
                    errors.push((
                        b.node,
                        format!("should have time signature {sig}/4, has {_sig}/4"),
                    ));
                    return None;
                }
            }
            Some(Type::Sequence(sig))
        }
        Term::Unimplemented(err) => {
            errors.push((node, format!("{err}")));
            None
        }
    }
}

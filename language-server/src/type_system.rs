use tree_sitter::Node;
use crate::language::Term;


pub enum Type {
    Sequence(u32),
    Bar(u32),
    Beat,
}

impl ToString for Type {
    fn to_string(&self) -> String {
        match self {
            Type::Sequence(sig) => format!("Sequence {sig}/4"),
            Type::Bar(sig) => format!("Bar {sig}/4"),
            Type::Beat => String::from("Beat"),
        }
    }
}

pub fn types<'a>(
    root: Node<'a>,
    errors: &mut Vec<(Node<'a>, String)>,
    doc_body: &str,
) -> Option<Type> {
    match Term::from(root) {
        Term::SourceFile(src) => types(src.exp()?, errors, doc_body),
        Term::Sequence(seq) => {
            let bars = seq.bars();
            if let Type::Bar(sig) = types(*bars.get(0)?, errors, doc_body)? {
                for b in bars {
                    match types(b, errors, doc_body)? {
                        Type::Bar(_sig) if _sig == sig => continue,
                        Type::Bar(_sig) => {
                            errors.push((b, format!("all bars in this sequence should have time signature {sig}/4, this has {_sig}/4")));
                            return None
                        },
                        _ => {
                            errors.push((b, format!("sequence can only contain bars")));
                            return None
                        },
                    }
                }
                return Some(Type::Sequence(sig))
            }
            None
        },
        Term::Bar(bar) => {
            let mut sig = 0;
            for b in bar.beats() {
                sig += 1;
                match types(b, errors, doc_body)? {
                    Type::Beat => continue,
                    _ => {
                        errors.push((b, format!("bar can only contain beats")));
                        return None
                    },
                }
            }
            Some(Type::Bar(sig))
        },
        Term::Hit => Some(Type::Beat),
        Term::Pause => Some(Type::Beat),
        Term::Unimplemented(err) => {
            errors.push((root, format!("{err}")));
            None
        },
    }
}
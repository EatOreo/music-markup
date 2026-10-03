use rpds::HashTrieMap;
use strum::IntoEnumIterator;

use crate::language::{standard_library::StdLibExtensions, type_system::Type};

pub struct ExtensionTypeSignature {
    pub caller: Type,
    pub args: Vec<Type>,
    pub returns: Type,
}

#[derive(Clone)]
pub struct TypeContext {
    extensions: HashTrieMap<String, ExtensionTypeSignature>,
}

impl TypeContext {
    pub fn extension_get(&self, name: &str) -> Option<&ExtensionTypeSignature> {
        self.extensions.get(name)
    }
    pub fn extension_add(&self, name: String, type_signature: ExtensionTypeSignature) -> Self {
        let extensions = self.extensions.insert(name, type_signature);
        TypeContext { extensions }
    }
    pub fn default() -> Self {
        let mut extensions = HashTrieMap::new();
        for ext in StdLibExtensions::iter() {
            let type_signature = match ext {
                StdLibExtensions::SourceAmplify => ExtensionTypeSignature {
                    caller: Type::Source,
                    args: vec![Type::Float],
                    returns: Type::Source,
                },
                StdLibExtensions::SourceSkipSecs => ExtensionTypeSignature {
                    caller: Type::Source,
                    args: vec![Type::Float],
                    returns: Type::Source,
                },
                StdLibExtensions::SourceReverb => ExtensionTypeSignature {
                    caller: Type::Source,
                    args: vec![Type::Float, Type::Float],
                    returns: Type::Source,
                },
                StdLibExtensions::SourceMix => ExtensionTypeSignature {
                    caller: Type::Source,
                    args: vec![Type::Source],
                    returns: Type::Source,
                },
            };
            extensions.insert_mut(ext.name().to_owned(), type_signature);
        }
        TypeContext { extensions }
    }
}

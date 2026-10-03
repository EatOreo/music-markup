use rpds::HashTrieMap;
use strum::{EnumIter, IntoEnumIterator};

use crate::language::type_system::Type;

#[derive(EnumIter)]
pub enum Extensions {
    SourceAmplify,
    SourceSkipSecs,
    SourceReverb,
}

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
    pub fn extension_add(
        &self,
        name: String,
        type_signature: ExtensionTypeSignature,
    ) -> TypeContext {
        let extensions = self.extensions.insert(name, type_signature);
        TypeContext { extensions }
    }

    pub fn default() -> TypeContext {
        let mut extensions = HashTrieMap::new();
        for e in Extensions::iter() {
            match e {
                Extensions::SourceAmplify => {
                    extensions.insert_mut(
                        "amplify".to_owned(),
                        ExtensionTypeSignature {
                            caller: Type::Source,
                            args: vec![Type::Float],
                            returns: Type::Source,
                        },
                    );
                }
                Extensions::SourceSkipSecs => {
                    extensions.insert_mut(
                        "skip_secs".to_owned(),
                        ExtensionTypeSignature {
                            caller: Type::Source,
                            args: vec![Type::Float],
                            returns: Type::Source,
                        },
                    );
                },
                Extensions::SourceReverb => {
                    extensions.insert_mut(
                        "reverb".to_owned(),
                        ExtensionTypeSignature {
                            caller: Type::Source,
                            args: vec![Type::Float, Type::Float],
                            returns: Type::Source,
                        },
                    );
                },
            }
        }

        TypeContext { extensions }
    }
}

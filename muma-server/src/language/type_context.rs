use crate::language::{
    standard_library::{StdLibExtensions, StdLibFunctions},
    type_system::Type,
};
use rpds::HashTrieMap;
use strum::IntoEnumIterator;

pub struct ExtensionTypeSignature {
    pub caller: Type,
    pub args: Vec<(String, Type)>,
    pub returns: Type,
}

pub struct FunctionTypeSignature {
    pub args: Vec<(String, Type)>,
    pub returns: Type,
}

pub struct TypeContext {
    extensions: HashTrieMap<String, ExtensionTypeSignature>,
    functions: HashTrieMap<String, FunctionTypeSignature>,
}

impl TypeContext {
    pub fn extension_get(&self, name: &str) -> Option<&ExtensionTypeSignature> {
        self.extensions.get(name)
    }
    pub fn extension_add(&self, name: String, type_signature: ExtensionTypeSignature) -> Self {
        let extensions = self.extensions.insert(name, type_signature);
        TypeContext {
            extensions,
            functions: self.functions.clone(),
        }
    }
    pub fn extensions_for_type(&self, caller_type: Type) -> Vec<(&String, &ExtensionTypeSignature)> {
        self.extensions
            .iter()
            .filter(|(_, sig)| sig.caller == caller_type)
            .collect()
    }
    pub fn function_get(&self, name: &str) -> Option<&FunctionTypeSignature> {
        self.functions.get(name)
    }
    pub fn functions(&self) -> Vec<(&String, &FunctionTypeSignature)> {
        self.functions
            .iter()
            .collect()
    }
    /// contains builtin types (standard_library.rs)
    pub fn new() -> Self {
        let mut extensions = HashTrieMap::new();
        for ext in StdLibExtensions::iter() {
            let type_signature = match ext {
                StdLibExtensions::SourceAmplify => ExtensionTypeSignature {
                    caller: Type::Source,
                    args: vec![("val".to_owned(), Type::Float)],
                    returns: Type::Source,
                },
                StdLibExtensions::SourceSkipSecs => ExtensionTypeSignature {
                    caller: Type::Source,
                    args: vec![("secs".to_owned(), Type::Float)],
                    returns: Type::Source,
                },
                StdLibExtensions::SourceReverb => ExtensionTypeSignature {
                    caller: Type::Source,
                    args: vec![("secs".to_owned(), Type::Float), ("amplitude".to_owned(), Type::Float)],
                    returns: Type::Source,
                },
                StdLibExtensions::SourceMix => ExtensionTypeSignature {
                    caller: Type::Source,
                    args: vec![("other".to_owned(), Type::Source)],
                    returns: Type::Source,
                },
                StdLibExtensions::SourceLowPass => ExtensionTypeSignature {
                    caller: Type::Source,
                    args: vec![("freq".to_owned(), Type::Float)],
                    returns: Type::Source,
                },
                StdLibExtensions::SourceFadeOut => ExtensionTypeSignature {
                    caller: Type::Source,
                    args: vec![("secs".to_owned(), Type::Float)],
                    returns: Type::Source,
                },
            };
            extensions.insert_mut(ext.name().to_owned(), type_signature);
        }
        let mut functions = HashTrieMap::new();
        for fun in StdLibFunctions::iter() {
            let type_signature = match fun {
                StdLibFunctions::SourceFromFile => FunctionTypeSignature {
                    args: vec![("file_path".to_owned(), Type::FilePath)],
                    returns: Type::Source,
                },
                StdLibFunctions::SourceFromSineWave => FunctionTypeSignature {
                    args: vec![("freq".to_owned(), Type::Float)],
                    returns: Type::Source,
                },
                StdLibFunctions::SourceFromTriangleWave => FunctionTypeSignature {
                    args: vec![("freq".to_owned(), Type::Float)],
                    returns: Type::Source,
                },
            };
            functions.insert_mut(fun.name().to_owned(), type_signature);
        }
        TypeContext {
            extensions,
            functions,
        }
    }
}
use crate::{
    language::standard_library::{StdLibExtensions, StdLibFunctions},
    common::file_manager::FileManager,
    sound_engine::semantics::Value
};
use rodio::{
    Source,
    source::{Buffered, SineWave, TriangleWave},
};
use rpds::HashTrieMap;
use std::{fmt::Display, sync::Arc, time::Duration};
use strum::IntoEnumIterator;

#[derive(Debug)]
pub enum FunError {
    ArgErr,
    MsgErr(String)
}

impl Display for FunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FunError::ArgErr => write!(f, "argument error"),
            FunError::MsgErr(msg) => write!(f, "{}", msg),
        }
    }
}
impl std::error::Error for FunError {}

type ExtValue = Box<dyn Fn(Value, Vec<Value>) -> Result<Value, FunError>>;
type FunctionValue = Box<dyn Fn(Vec<Value>) -> Result<Value, FunError>>;

pub struct ValueStore {
    extensions: HashTrieMap<String, ExtValue>,
    functions: HashTrieMap<String, FunctionValue>,
}

impl ValueStore {
    pub fn extension_get(&self, name: &str) -> Option<&ExtValue> {
        self.extensions.get(name)
    }
    pub fn extension_add(&self, name: String, type_signature: ExtValue) -> Self {
        let extensions = self.extensions.insert(name, type_signature);
        ValueStore {
            extensions,
            functions: self.functions.clone(),
        }
    }
    pub fn function_get(&self, name: &str) -> Option<&FunctionValue> {
        self.functions.get(name)
    }
    /// contains builtin types (standard_library.rs)
    pub fn new(file_manager: &FileManager) -> Self {
        let mut extensions = HashTrieMap::new();
        for ext in StdLibExtensions::iter() {
            let ext_value: ExtValue = match ext {
                StdLibExtensions::SourceAmplify => Box::new(|caller, args| {
                    let (Value::Source(src), Some(Value::Float(val))) = (caller, args.get(0))
                    else {
                        return Err(FunError::ArgErr);
                    };
                    Ok(Value::Source(Box::new(src.amplify(*val))))
                }),
                StdLibExtensions::SourceSkipSecs => Box::new(|caller, args| {
                    let (Value::Source(src), Some(Value::Float(secs))) = (caller, args.get(0))
                    else {
                        return Err(FunError::ArgErr);
                    };
                    Ok(Value::Source(Box::new(
                        src.skip_duration(Duration::from_secs_f32(*secs)),
                    )))
                }),
                StdLibExtensions::SourceReverb => Box::new(|caller, args| {
                    let (Value::Source(src), Some(Value::Float(secs)), Some(Value::Float(ampli))) =
                        (caller, args.get(0), args.get(1))
                    else {
                        return Err(FunError::ArgErr);
                    };
                    Ok(Value::Source(Box::new(
                        src.reverb(Duration::from_secs_f32(*secs), *ampli),
                    )))
                }),
                StdLibExtensions::SourceMix => Box::new(|caller, args| {
                    let (Value::Source(src), Some(Value::Source(other))) = (caller, args.get(0))
                    else {
                        return Err(FunError::ArgErr);
                    };
                    Ok(Value::Source(Box::new(src.mix(other.clone()))))
                }),
                StdLibExtensions::SourceLowPass => Box::new(|caller, args| {
                    let (Value::Source(src), Some(Value::Float(freq))) = (caller, args.get(0))
                    else {
                        return Err(FunError::ArgErr);
                    };
                    Ok(Value::Source(Box::new(src.low_pass(*freq as u32))))
                }),
                StdLibExtensions::SourceFadeOut => Box::new(|caller, args| {
                    let (Value::Source(src), Some(Value::Float(secs))) = (caller, args.get(0))
                    else {
                        return Err(FunError::ArgErr);
                    };
                    Ok(Value::Source(Box::new(
                        src.fade_out(Duration::from_secs_f32(*secs)),
                    )))
                }),
            };
            extensions.insert_mut(ext.name().to_owned(), ext_value);
        }
        let mut functions = HashTrieMap::new();
        for fun in StdLibFunctions::iter() {
            let fun_value: FunctionValue = match fun {
                StdLibFunctions::SourceFromFile => {
                    let file_manager = Arc::clone(file_manager);
                    Box::new(move |args| {
                        let Some(Value::FilePath(relative_to, path)) = args.get(0) else {
                            return Err(FunError::ArgErr);
                        };
                        let mut files = file_manager.lock().map_err(|e| FunError::MsgErr(e.to_string()))?;
                        let src = files.load_source(relative_to, path).map_err(|e| FunError::MsgErr(e.to_string()))?;
                        return Ok(Value::Source(Box::new(Buffered::clone(&src))));
                    })
                }
                StdLibFunctions::SourceFromSineWave => Box::new(|args| {
                    let Some(Value::Float(freq)) = args.get(0) else {
                        return Err(FunError::ArgErr);
                    };
                    if *freq > 0.0 {
                        Ok(Value::Source(Box::new(SineWave::new(*freq).amplify(0.08))))
                    } else {
                        Err(FunError::MsgErr(
                            "sine constructor argument must be positive Float value".to_string()
                        ))
                    }
                }),
                StdLibFunctions::SourceFromTriangleWave => Box::new(|args| {
                    let Some(Value::Float(freq)) = args.get(0) else {
                        return Err(FunError::ArgErr);
                    };
                    if *freq > 0.0 {
                        Ok(Value::Source(Box::new(
                            TriangleWave::new(*freq).amplify(0.06),
                        )))
                    } else {
                        Err(FunError::MsgErr(
                            "triangle constructor argument must be positive Float value".to_string()
                        ))
                    }
                }),
            };
            functions.insert_mut(fun.name().to_owned(), fun_value);
        }
        ValueStore {
            extensions,
            functions: functions,
        }
    }
}

use crate::{
    language::standard_library::{StdLibExtensions, StdLibFunctions},
    sound_engine::{instrument::BufferedFileCache, semantics::Value},
};
use anyhow::{Result, anyhow};
use rodio::{
    Decoder, Source,
    source::{Buffered, SineWave, TriangleWave},
};
use rpds::HashTrieMap;
use std::{fs::File, rc::Rc, time::Duration};
use strum::IntoEnumIterator;

type ExtValue = Box<dyn Fn(Value, Vec<Value>) -> Result<Value>>;
type FunctionValue = Box<dyn Fn(Vec<Value>) -> Result<Value>>;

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
    pub fn default(buffered_file_source_cache: &BufferedFileCache) -> Self {
        let mut extensions = HashTrieMap::new();
        for ext in StdLibExtensions::iter() {
            let ext_value: ExtValue = match ext {
                StdLibExtensions::SourceAmplify => Box::new(|caller, args| {
                    let (Value::Source(src), Some(Value::Float(val))) = (caller, args.get(0))
                    else {
                        return Err(anyhow!("argument error"));
                    };
                    Ok(Value::Source(Box::new(src.amplify(*val))))
                }),
                StdLibExtensions::SourceSkipSecs => Box::new(|caller, args| {
                    let (Value::Source(src), Some(Value::Float(secs))) = (caller, args.get(0))
                    else {
                        return Err(anyhow!("argument error"));
                    };
                    Ok(Value::Source(Box::new(
                        src.skip_duration(Duration::from_secs_f32(*secs)),
                    )))
                }),
                StdLibExtensions::SourceReverb => Box::new(|caller, args| {
                    let (Value::Source(src), Some(Value::Float(secs)), Some(Value::Float(ampli))) =
                        (caller, args.get(0), args.get(1))
                    else {
                        return Err(anyhow!("argument error"));
                    };
                    Ok(Value::Source(Box::new(
                        src.reverb(Duration::from_secs_f32(*secs), *ampli),
                    )))
                }),
                StdLibExtensions::SourceMix => Box::new(|caller, args| {
                    let (Value::Source(src), Some(Value::Source(other))) = (caller, args.get(0))
                    else {
                        return Err(anyhow!("argument error"));
                    };
                    Ok(Value::Source(Box::new(src.mix(other.clone()))))
                }),
            };
            extensions.insert_mut(ext.name().to_owned(), ext_value);
        }
        let mut functions = HashTrieMap::new();
        for fun in StdLibFunctions::iter() {
            let fun_value: FunctionValue = match fun {
                StdLibFunctions::SourceFromFile => {
                    let buffered_cache = Rc::clone(buffered_file_source_cache);
                    Box::new(move |args| {
                        let Some(Value::FilePath(path)) = args.get(0) else {
                            return Err(anyhow!("argument error"));
                        };
                        let mut cache = buffered_cache.borrow_mut();
                        let src = if let Some(source) = cache.get(path) {
                            Buffered::clone(source)
                        } else {
                            // TODO: this should check relative to the source file not where the server is running!?!
                            let file = match File::open(&path) {
                                Ok(file) => file,
                                Err(err) => {
                                    return Err(err.into());
                                }
                            };
                            let source = match Decoder::try_from(file) {
                                Ok(source) => source.buffered(),
                                Err(err) => return Err(err.into()),
                            };
                            cache.insert(path.to_owned(), Buffered::clone(&source));
                            source
                        };
                        return Ok(Value::Source(Box::new(Buffered::clone(&src))));
                    })
                }
                StdLibFunctions::SourceFromSineWave => Box::new(|args| {
                    let Some(Value::Float(freq)) = args.get(0) else {
                        return Err(anyhow!("argument error"));
                    };
                    if *freq > 0.0 {
                        Ok(Value::Source(Box::new(SineWave::new(*freq).amplify(0.08))))
                    } else {
                        Err(anyhow!(
                            "sine constructor argument must be positive Float value"
                        ))
                    }
                }),
                StdLibFunctions::SourceFromTriangleWave => Box::new(|args| {
                    let Some(Value::Float(freq)) = args.get(0) else {
                        return Err(anyhow!("argument error"));
                    };
                    if *freq > 0.0 {
                        Ok(Value::Source(Box::new(
                            TriangleWave::new(*freq).amplify(0.06),
                        )))
                    } else {
                        Err(anyhow!(
                            "triangle constructor argument must be positive Float value"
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

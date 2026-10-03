use std::time::Duration;

use crate::{language::standard_library::StdLibExtensions, sound_engine::semantics::Value};
use anyhow::{Result, anyhow};
use rodio::Source;
use rpds::HashTrieMap;
use strum::IntoEnumIterator;

type ExtValue = Box<dyn Fn(Value, Vec<Value>) -> Result<Value>>;

pub struct ValueStore {
    extensions: HashTrieMap<String, ExtValue>,
}

impl ValueStore {
    pub fn extension_get(&self, name: &str) -> Option<&ExtValue> {
        self.extensions.get(name)
    }
    pub fn extension_add(&self, name: String, type_signature: ExtValue) -> Self {
        let extensions = self.extensions.insert(name, type_signature);
        ValueStore { extensions }
    }
    pub fn default() -> Self {
        let mut extensions = HashTrieMap::new();
        for ext in StdLibExtensions::iter() {
            let ext_value: ExtValue = match ext {
                StdLibExtensions::SourceAmplify => Box::new(|caller, arguments| {
                    let (Value::Source(src), Some(Value::Float(val))) = (caller, arguments.get(0))
                    else {
                        return Err(anyhow!("argument error"));
                    };
                    Ok(Value::Source(Box::new(src.amplify(*val))))
                }),
                StdLibExtensions::SourceSkipSecs => Box::new(|caller, arguments| {
                    let (Value::Source(src), Some(Value::Float(secs))) = (caller, arguments.get(0))
                    else {
                        return Err(anyhow!("argument error"));
                    };
                    Ok(Value::Source(Box::new(
                        src.skip_duration(Duration::from_secs_f32(*secs)),
                    )))
                }),
                StdLibExtensions::SourceReverb => Box::new(|caller, arguments| {
                    let (Value::Source(src), Some(Value::Float(secs)), Some(Value::Float(ampli))) =
                        (caller, arguments.get(0), arguments.get(1))
                    else {
                        return Err(anyhow!("argument error"));
                    };
                    Ok(Value::Source(Box::new(
                        src.reverb(Duration::from_secs_f32(*secs), *ampli),
                    )))
                }),
                StdLibExtensions::SourceMix => Box::new(|caller, arguments| {
                    let (Value::Source(src), Some(Value::Source(other))) =
                        (caller, arguments.get(0))
                    else {
                        return Err(anyhow!("argument error"));
                    };
                    Ok(Value::Source(Box::new(
                        src.mix(other.clone()),
                    )))
                }),
            };
            extensions.insert_mut(ext.name().to_owned(), ext_value);
        }

        ValueStore { extensions }
    }
}

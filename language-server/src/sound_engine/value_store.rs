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
        let mut extensions: HashTrieMap<String, ExtValue> = HashTrieMap::new();
        for e in StdLibExtensions::iter() {
            match e {
                StdLibExtensions::SourceAmplify => {
                    extensions.insert_mut(
                        e.name().to_owned(),
                        Box::new(|caller, arguments| {
                            if let (Value::Source(src), Some(Value::Float(val))) =
                                (caller, arguments.get(0))
                            {
                                Ok(Value::Source(Box::new(src.amplify(*val))))
                            } else {
                                Err(anyhow!("argument error"))
                            }
                        }),
                    );
                }
                StdLibExtensions::SourceSkipSecs => {
                    extensions.insert_mut(
                        e.name().to_owned(),
                        Box::new(|caller, arguments| {
                            if let (Value::Source(src), Some(Value::Float(secs))) =
                                (caller, arguments.get(0))
                            {
                                Ok(Value::Source(Box::new(
                                    src.skip_duration(Duration::from_secs_f32(*secs)),
                                )))
                            } else {
                                Err(anyhow!("argument error"))
                            }
                        }),
                    );
                }
                StdLibExtensions::SourceReverb => {
                    extensions.insert_mut(
                        e.name().to_owned(),
                        Box::new(|caller, arguments| {
                            if let (
                                Value::Source(src),
                                Some(Value::Float(secs)),
                                Some(Value::Float(ampli)),
                            ) = (caller, arguments.get(0), arguments.get(1))
                            {
                                Ok(Value::Source(Box::new(
                                    src.reverb(Duration::from_secs_f32(*secs), *ampli),
                                )))
                            } else {
                                Err(anyhow!("argument error"))
                            }
                        }),
                    );
                }
            }
        }

        ValueStore { extensions }
    }
}

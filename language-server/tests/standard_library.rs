use std::collections::{HashMap, LinkedList};

use language_server::{
    language::{standard_library::StdLibExtensions, type_context::TypeContext, type_system::Type},
    sound_engine::{
        instrument::{NodeInstrument, SourceBox},
        semantics::Value,
        value_store::ValueStore,
    },
};
use rodio::source::SineWave;
use strum::IntoEnumIterator;

// TODO: fuzz?
fn some_value(of_type: &Type) -> Value {
    match of_type {
        Type::Sequence(_, _) => Value::SeqSlice(LinkedList::new()),
        Type::Instrument(keys) => {
            let mut key_source_map: HashMap<char, SourceBox> = HashMap::new();
            for k in keys {
                key_source_map.insert(*k, Box::new(SineWave::new(1.0)));
            }
            Value::Instrument(NodeInstrument::new(key_source_map))
        }
        Type::Playable => Value::Play(NodeInstrument::new(HashMap::new()), LinkedList::new()),
        Type::Source => Value::Source(Box::new(SineWave::new(1.0))),
        Type::Float => Value::Float(1.0),
        Type::FilePath => Value::FilePath("./samples/test.mp3".to_owned()),
    }
}

// tests soundness of the std lib extensions
// given well typed arguments a function should always evaluate to a well typed value
#[test]
fn default_value_store_matches_type_context_extensions() {
    let type_context = TypeContext::default();
    let value_store = ValueStore::default();

    for ext in StdLibExtensions::iter() {
        let type_signature = type_context.extension_get(ext.name()).unwrap();
        let ext_value = value_store.extension_get(ext.name()).unwrap();
        let caller = some_value(&type_signature.caller);
        let args = type_signature.args.iter().map(|a| some_value(a));
        let result = ext_value(caller, args.collect()).unwrap();
        assert_eq!(
            std::mem::discriminant(&result),
            std::mem::discriminant(&some_value(&type_signature.returns)),
        )
    }
}

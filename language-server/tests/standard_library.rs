use std::{
    cell::RefCell,
    collections::{HashMap, LinkedList},
    rc::Rc,
};

use language_server::{
    language::{
        standard_library::{StdLibExtensions, StdLibFunctions},
        type_context::TypeContext,
        type_system::Type,
    },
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
        Type::FilePath => Value::FilePath("../samples/NY_PREKICK.wav".to_owned()), // depends on file existing!
    }
}

fn display_value(val: &Value) -> String {
    match val {
        Value::Play(_, _) => "(...) ! (...)".to_owned(),
        Value::SeqSlice(_) => "|...|".to_owned(),
        Value::Instrument(_) => "Inst {...}".to_owned(),
        Value::Source(_) => "some_source".to_owned(),
        Value::Float(f) => f.to_string(),
        Value::FilePath(fp) => fp.to_owned(),
    }
}

fn display_args(args: Vec<Value>) -> String {
    let mut args = args.iter().map(display_value).collect::<Vec<String>>();
    args.sort();
    let args = args.join(",");
    args
}

// tests soundness of the std lib extensions
// given well typed arguments a function should always evaluate to a well typed value or runtime error
#[test]
fn default_value_store_matches_type_context_extensions() {
    let type_context = TypeContext::default();
    let value_store = ValueStore::default(&Rc::new(RefCell::new(HashMap::new())));

    for ext in StdLibExtensions::iter() {
        let type_signature = type_context.extension_get(ext.name()).unwrap();
        let ext_value = value_store.extension_get(ext.name()).unwrap();
        let caller = some_value(&type_signature.caller);
        let caller_string = display_value(&caller);
        let args = type_signature.args.iter().map(|a| some_value(a));
        let result = ext_value(caller, args.clone().collect());
        assert!(
            matches!(result, Ok(_)),
            "runtime error of extension \"{}.{}({})\": {:#}",
            ext.name(),
            caller_string,
            display_args(args.collect()),
            result.err().unwrap()
        );
        assert_eq!(
            std::mem::discriminant(&result.unwrap()),
            std::mem::discriminant(&some_value(&type_signature.returns)),
            "signature of extension \"{}.{}({})\"",
            ext.name(),
            caller_string,
            display_args(args.collect())
        )
    }
}

#[test]
fn default_value_store_matches_type_context_functions() {
    let type_context = TypeContext::default();
    let value_store = ValueStore::default(&Rc::new(RefCell::new(HashMap::new())));

    for fun in StdLibFunctions::iter() {
        let type_signature = type_context.function_get(fun.name()).unwrap();
        let fun_value = value_store.function_get(fun.name()).unwrap();
        let args = type_signature.args.iter().map(|a| some_value(a));
        let result = fun_value(args.clone().collect());
        assert!(
            matches!(result, Ok(_)),
            "runtime error of function \"{}({})\": {:#}",
            fun.name(),
            display_args(args.collect()),
            result.err().unwrap()
        );
        assert_eq!(
            std::mem::discriminant(&result.unwrap()),
            std::mem::discriminant(&some_value(&type_signature.returns)),
            "signature of function \"{}({})\"",
            fun.name(),
            display_args(args.collect())
        )
    }
}

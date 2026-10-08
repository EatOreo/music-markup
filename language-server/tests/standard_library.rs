use std::{
    cell::RefCell, collections::{HashMap, LinkedList}, path::PathBuf, rc::Rc,
};

use language_server::{
    language::{
        standard_library::{StdLibExtensions, StdLibFunctions},
        type_context::TypeContext,
        type_system::Type,
    }, sound_engine::{
        file_manager::FileManagerCore, instrument::{NodeInstrument, SourceBox}, semantics::Value, value_store::ValueStore,
    },
};
use lsp_types::Uri;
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
        Type::FilePath => Value::FilePath("../muke-examples/assets/kick.m4a".to_owned()), // depends on file existing!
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
    let value_store = ValueStore::default(&Rc::new(RefCell::new(FileManagerCore::new())));

    for ext in StdLibExtensions::iter() {
        let type_signature = type_context.extension_get(ext.name()).unwrap();
        let ext_value = value_store.extension_get(ext.name()).unwrap();
        let caller = some_value(&type_signature.caller);
        let caller_string = display_value(&caller);
        let args = type_signature.args.iter().map(|(_, t)| some_value(t));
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
    let mut file_manager_core = FileManagerCore::new();
    let project_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let active_doc = Uri::from_file_path(project_root.join("test.muke")).ok();
    file_manager_core.update_active_doc(active_doc.as_ref());
    // TODO: file manager core could be turned into a trait that could be mocked? or could just add test asset folder
    let value_store = ValueStore::default(&Rc::new(RefCell::new(file_manager_core)));

    for fun in StdLibFunctions::iter() {
        let type_signature = type_context.function_get(fun.name()).unwrap();
        let fun_value = value_store.function_get(fun.name()).unwrap();
        let args = type_signature.args.iter().map(|(_, t)| some_value(t));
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

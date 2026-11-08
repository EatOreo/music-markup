use std::sync::{Mutex, OnceLock};
use muma_server::{lsp::muma_parser::MumaParser, sound_engine::instrument::SourceBox};
use rodio::{Source, source::SineWave};
use tree_sitter::{Tree};

static MUMA_PARSER: OnceLock<Mutex<MumaParser>> = OnceLock::new();
pub fn muma_parser() -> &'static Mutex<MumaParser> {
    MUMA_PARSER.get_or_init(|| {
        let muma_parser = MumaParser::default();
        Mutex::new(muma_parser)
    })
}
pub fn parse_tree(doc_body: &str) -> Tree {
    muma_parser().lock().unwrap().parser.parse(doc_body, None).unwrap()
}

#[allow(dead_code)] // is used tho, don't why there is warning
pub fn gentle_sine(freq: f32) -> SourceBox {
    Box::new(SineWave::new(freq).amplify(0.08))
}
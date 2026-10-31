use std::sync::{Mutex, OnceLock};
use muma_server::lsp::muma_parser::MumaParser;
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
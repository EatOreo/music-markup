use std::sync::{Mutex, OnceLock};

use tree_sitter::{Parser, Tree};

static PARSER: OnceLock<Mutex<Parser>> = OnceLock::new();
fn parser() -> &'static Mutex<Parser> {
    PARSER.get_or_init(|| {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_muke::LANGUAGE.into())
            .unwrap();
        Mutex::new(parser)
    })
}
pub fn parse_tree(doc_body: &str) -> Tree {
    parser().lock().unwrap().parse(doc_body, None).unwrap()
}
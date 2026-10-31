use tree_sitter::{Language, Parser, Query};

/// wraps tree-sitter-muma
pub struct MumaParser {
    pub parser: Parser,
    pub highlights_query: Query,
    pub instruments_query: Query,
}

impl Default for MumaParser {
    fn default() -> Self {
        let language: Language = tree_sitter_muma::LANGUAGE.into();
        let mut parser = Parser::new();
        // the expects will either never fail or there will be an error in tree-sitter-muma,
        // in that case it will be found instantly when running the server
        parser
            .set_language(&language)
            .expect("Error loading tree sitter muma grammar");
        let highlights_query = Query::new(&language, tree_sitter_muma::HIGHLIGHTS_QUERY)
            .expect("Error loading tree sitter muma highlights query");
        let instruments_query = Query::new(&language, "(instrument) @instrument")
            .expect("Error making tree sitter muma instruments query");
        Self {
            parser,
            highlights_query,
            instruments_query,
        }
    }
}
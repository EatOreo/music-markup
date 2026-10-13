use crate::common::{state::Doc, util::range_convert};
use color_eyre::eyre::eyre;
use lsp_types::{SemanticToken, SemanticTokenTypes, SemanticTokens, SemanticTokensParams};
use strum::EnumIter;
use tree_sitter::{Query, QueryCursor, StreamingIterator};

// the type of each token is assigned in: tree-sitter-muma/queries/highlights.scm
// cd tree-sitter-muma/ && cat ../muma-examples/c_120bpm.muma | tree-sitter highlight

#[derive(EnumIter, Clone, Copy)]
pub enum TokenType {
    Type,
    Parameter,
    Method,
    Macro,
    Keyword,
    Number,
    Variable,

    TypeParameter,
    Enum,
    EnumMember,
    String,
    Regexp,
    Namespace,
    Decorator
}

impl Into<String> for TokenType {
    fn into(self) -> String {
        match self {
            TokenType::Namespace => SemanticTokenTypes::Namespace.into(),
            TokenType::Type => SemanticTokenTypes::Type.into(),
            TokenType::Enum => SemanticTokenTypes::Enum.into(),
            TokenType::TypeParameter => SemanticTokenTypes::TypeParameter.into(),
            TokenType::Parameter => SemanticTokenTypes::Parameter.into(),
            TokenType::Variable => SemanticTokenTypes::Variable.into(),
            TokenType::EnumMember => SemanticTokenTypes::EnumMember.into(),
            TokenType::Method => SemanticTokenTypes::Method.into(),
            TokenType::Macro => SemanticTokenTypes::Macro.into(),
            TokenType::Keyword => SemanticTokenTypes::Keyword.into(),
            TokenType::String => SemanticTokenTypes::String.into(),
            TokenType::Number => SemanticTokenTypes::Number.into(),
            TokenType::Regexp => SemanticTokenTypes::Regexp.into(),
            TokenType::Decorator => SemanticTokenTypes::Decorator.into(),
        }
    }
}

impl TokenType {
    // converts from tree-sitter highlight token names to lsp semantic token types
    fn try_from_tree_sitter_highlight(capture_name: &str) -> color_eyre::Result<Self> {
        match capture_name {
            "constructor" => Ok(TokenType::Type),
            "variable" => Ok(TokenType::Variable),
            "function" => Ok(TokenType::Method),
            "number" => Ok(TokenType::Number),
            "parameter" => Ok(TokenType::Parameter),
            "punctuation.delimiter" => Ok(TokenType::Decorator),
            "keyword" => Ok(TokenType::Keyword),
            undefined => Err(eyre!(
                "mapping from tree-sitter highlight name to lsp semantic token not implemented {}",
                undefined
            )),
        }
    }
}

pub fn compute_semantic_tokens(
    doc: &Doc,
    _params: SemanticTokensParams,
    highlights_query: &Query,
) -> SemanticTokens {
    // TODO: if optimizations needed it should be pretty straight forward to
    // implement textDocument/semanticTokens/range, just use the smallest node spanning the range instead of root node
    let mut tokens: Vec<(tree_sitter::Range, TokenType)> = vec![];
    let mut cursor = QueryCursor::new();
    cursor
        .matches(&highlights_query, doc.tree.root_node(), doc.body.as_bytes())
        .for_each(|query_match| {
            for capture in query_match.captures {
                capture.index;
                let capture_name = highlights_query.capture_names()[capture.index as usize];
                if let Ok(token_type) = TokenType::try_from_tree_sitter_highlight(capture_name) {
                    tokens.push((capture.node.range(), token_type));
                }
            }
        });

    // tokens.sort_unstable_by_key(|(r, _)| r.start_byte);
    let mut last_line = 0;
    let mut last_start = 0;

    let data = tokens
        .iter()
        .filter_map(|(range, token_type)| {
            let length: u32 = (range.end_byte - range.start_byte).try_into().ok()?;
            (length > 0).then_some({
                let range = range_convert(*range).ok()?;
                let pos = range.start;
                let delta_line = pos.line - last_line;
                let delta_start = if pos.line == last_line {
                    pos.character - last_start
                } else {
                    pos.character
                };
                last_line = pos.line;
                last_start = pos.character;
                SemanticToken {
                    delta_line,
                    delta_start,
                    length,
                    token_type: *token_type as u32,
                    token_modifiers_bitset: 0,
                }
            })
        })
        .collect();
    SemanticTokens {
        result_id: None,
        data,
    }
}

#[test]
fn tree_sitter_highligt_map_to_semantic_token_defined_for_all() {
    let highlights_query = Query::new(&tree_sitter_muma::LANGUAGE.into(), tree_sitter_muma::HIGHLIGHTS_QUERY)
        .expect("Error loading tree sitter muma highlights query");
    for name in highlights_query.capture_names() {
        let token_type = TokenType::try_from_tree_sitter_highlight(name);
        assert!(matches!(token_type, Ok(_)), "tree sitter highlight \"{}\"", name)
    }
}
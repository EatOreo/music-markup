use crate::{
    common::{state::Doc, util::range_convert},
    language::language::Term,
};
use lsp_types::{SemanticToken, SemanticTokenTypes, SemanticTokens, SemanticTokensParams};
use strum::EnumIter;
use tree_sitter::{Query, QueryCursor, StreamingIterator};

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
        }
    }
}

pub fn compute_semantic_tokens(doc: &Doc, _params: SemanticTokensParams, highlights_query: &Query) -> SemanticTokens {
    let mut tokens: Vec<(tree_sitter::Range, TokenType)> = vec![];

    // let mut cursor = QueryCursor::new();
    // let captures = cursor.captures(&highlights_query, doc.tree.root_node(), doc.body.as_bytes());
    // captures.for_each(|(query_match, _)| {
    //     for capture in query_match.captures {
    //         capture.index;
    //         capture.node.range();
    //         tokens.push((capture.node.range(), TokenType::Macro));

    //     }
    // });

    let mut cursor = doc.tree.root_node().walk();


    'outer: loop {
        if !cursor.goto_first_child() {
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    break 'outer;
                }
            }
        }
        if let Ok(term) = Term::try_from(cursor.node()){
            match term {
                Term::Float(float) => {
                    tokens.push((float.node.range(), TokenType::Number));
                }
                Term::FilePath(fp) => {
                    if let Some(at_sign) = fp.node.child(0) {
                        tokens.push((at_sign.range(), TokenType::Macro));
                        tokens.push((
                            tree_sitter::Range {
                                start_byte: at_sign.range().end_byte,
                                end_byte: fp.node.range().end_byte,
                                start_point: at_sign.range().end_point,
                                end_point: fp.node.range().end_point,
                            },
                            TokenType::String
                        ));
                    }
                }
                Term::Sequence(_) => (),
                Term::SeqMix(seq_mix) => {
                    if let Some(keyword) = seq_mix.node.child(0) {
                        tokens.push((keyword.range(), TokenType::Type));
                    }
                }
                Term::Instrument(inst) => {
                    if let Some(keyword) = inst.node.child(0) {
                        tokens.push((keyword.range(), TokenType::Type));
                    }
                    for k in inst.keys() {
                        if let Ok(key_node) = k.key_node() {
                            tokens.push((key_node.range(), TokenType::EnumMember));
                        }
                    }
                }
                Term::SeqApp(_) => (),
                Term::ExtApp(ext_app) => {
                    if let Ok(name) = ext_app.name() {
                        tokens.push((name.node.range(), TokenType::Method));
                    }
                }
                Term::FunctionApp(fun_app) => {
                    if let Ok(name) = fun_app.name() {
                        tokens.push((name.node.range(), TokenType::Variable));
                    }
                }
            }
        }
    }

    tokens.sort_unstable_by_key(|(r, _)| r.start_byte);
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

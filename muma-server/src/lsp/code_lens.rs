use crate::{
    common::{state::Doc, util::range_of_node}, lsp::commands::Commands,
};
use lsp_types::{CodeLens, CodeLensParams, Command};
use tree_sitter::{Query, QueryCursor, StreamingIterator};

pub fn compute_code_lens(doc: &Doc, params: CodeLensParams, inst_query: &Query) -> Vec<CodeLens> {
    let mut lenses = vec![];
    let Ok(uri) = serde_json::to_value(params.text_document.uri.clone()) else {
        return lenses;
    };

    let mut cursor = QueryCursor::new();
    cursor
        .matches(&inst_query, doc.tree.root_node(), doc.body.as_bytes())
        .for_each(|query_match| {
            for capture in query_match.captures {
                if let Ok(range) = range_of_node(capture.node)
                    && let Ok(start) = serde_json::to_value(range.start)
                    && let Ok(end) = serde_json::to_value(range.end)
                {
                    let lens = CodeLens {
                        range: range,
                        command: Some(Command {
                            title: "Play Instrument".to_owned(),
                            tooltip: None,
                            command: Commands::PlayInstrument.into(),
                            arguments: Some(vec![uri.clone(), start, end]),
                        }),
                        data: None,
                    };
                    lenses.push(lens);
                }
            }
        });

    lenses
}

use crate::{common::state::Doc, lsp::commands::Commands};
use lsp_types::{CodeLens, CodeLensParams, Command, Position, Range};

pub fn compute_code_lens(_doc: &Doc, params: CodeLensParams) -> Vec<CodeLens> {
    let mut lenses = vec![];

    // TODO: loop over all instruments in document
    if let Ok(uri) = serde_json::to_value(params.text_document.uri.clone())
        && let Ok(pos) = serde_json::to_value(Position::new(2, 0))
    {
        let lens = CodeLens {
            range: Range::default(),
            command: Some(Command {
                title: "Play Instrument".to_owned(),
                tooltip: None,
                command: Commands::PlayInstrument.into(),
                arguments: Some(vec![uri, pos]),
            }),
            data: None,
        };
        lenses.push(lens);
    }

    lenses
}

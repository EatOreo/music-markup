use crate::{
    NotifyTUI,
    common::{file_manager::FileManager, state::ServerState},
    lsp::{
        code_lens::compute_code_lens, commands::execute_command, completion::compute_completions,
        hover::compute_hover, muma_parser::MumaParser, semantic_tokens::compute_semantic_tokens,
    },
};
use color_eyre::eyre::eyre;
use crossbeam_channel::Sender;
use lsp_types::{
    CodeLensParams, CodeLensRequest, CompletionParams, CompletionRequest, ExecuteCommandParams,
    ExecuteCommandRequest, HoverParams, HoverRequest, LspRequestMethod, Request,
    SemanticTokensParams, SemanticTokensRequest,
};

pub fn handle_request(
    req: lsp_server::Request,
    state: &ServerState,
    file_manager: &FileManager,
    muma_parser: &MumaParser,
    tui_sender: &Sender<NotifyTUI>,
) -> color_eyre::Result<lsp_server::Response> {
    // TODO: should return lsp_types::Response::new_err instead of "?"? so should not be a Result
    let method: LspRequestMethod = req.method.into();
    match method {
        HoverRequest::METHOD => {
            let params: HoverParams = serde_json::from_value(req.params)?;
            let doc = &state.docs[&params.text_document_position_params.text_document.uri];
            match compute_hover(&doc, params) {
                Some(response) => Ok(lsp_server::Response::new_ok(req.id, response)),
                None => Ok(lsp_server::Response {
                    id: req.id,
                    result: Some(serde_json::Value::Null),
                    error: None,
                }),
            }
        }
        SemanticTokensRequest::METHOD => {
            let params: SemanticTokensParams = serde_json::from_value(req.params)?;
            let doc = &state.docs[&params.text_document.uri];
            let response = compute_semantic_tokens(doc, params, &muma_parser.highlights_query);
            Ok(lsp_server::Response::new_ok(req.id, response))
        }
        CompletionRequest::METHOD => {
            // TODO: pass file_manager
            let params: CompletionParams = serde_json::from_value(req.params)?;
            let doc = &state.docs[&params.text_document_position_params.text_document.uri];
            let response = compute_completions(doc, params);
            Ok(lsp_server::Response::new_ok(req.id, response))
        }
        ExecuteCommandRequest::METHOD => {
            let params: ExecuteCommandParams = serde_json::from_value(req.params)?;
            execute_command(state, params, &file_manager, tui_sender)?;
            Ok(lsp_server::Response {
                id: req.id,
                result: Some(serde_json::Value::Null),
                error: None,
            })
        }
        CodeLensRequest::METHOD => {
            let params: CodeLensParams = serde_json::from_value(req.params)?;
            let doc = &state.docs[&params.text_document.uri];
            let response = compute_code_lens(doc, params, &muma_parser.instruments_query);
            Ok(lsp_server::Response::new_ok(req.id, response))
        }
        unimplemented => Err(eyre!(
            "request method not implemented by language server!: {unimplemented}. Either client should not send request or server should not advertise the capability."
        )),
    }
}

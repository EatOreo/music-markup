use crate::{
    common::state::ServerState,
    lsp::{
        completion::compute_completions, hover::compute_hover, lsp::MukeParser,
        semantic_tokens::compute_semantic_tokens,
    },
};
use color_eyre::eyre::eyre;
use lsp_server::Message;
use lsp_types::{
    CompletionParams, CompletionRequest, HoverParams, HoverRequest, LspRequestMethod, Request,
    SemanticTokensParams, SemanticTokensRequest,
};

pub fn handle_request(
    req: &lsp_server::Request,
    state: &ServerState,
    muke_parser: &MukeParser,
) -> color_eyre::Result<Message> {
    let method: LspRequestMethod = req.method.clone().into();
    match method {
        HoverRequest::METHOD => {
            let params: HoverParams = serde_json::from_value(req.params.clone())?;
            let doc = &state.docs[&params.text_document_position_params.text_document.uri];
            match compute_hover(&doc, params) {
                Some(response) => Ok(Message::Response(lsp_server::Response::new_ok(
                    req.id.clone(),
                    response,
                ))),
                None => Ok(Message::Response(lsp_server::Response {
                    id: req.id.clone(),
                    result: Some(serde_json::Value::Null),
                    error: None,
                })),
            }
        }
        SemanticTokensRequest::METHOD => {
            let params: SemanticTokensParams = serde_json::from_value(req.params.clone())?;
            let doc = &state.docs[&params.text_document.uri];
            let response = compute_semantic_tokens(doc, params, &muke_parser.highlights_query);
            Ok(Message::Response(lsp_server::Response::new_ok(
                req.id.clone(),
                response,
            )))
        }
        CompletionRequest::METHOD => {
            let params: CompletionParams = serde_json::from_value(req.params.clone())?;
            let doc = &state.docs[&params.text_document_position_params.text_document.uri];
            let response = compute_completions(doc, params);
            Ok(Message::Response(lsp_server::Response::new_ok(
                req.id.clone(),
                response,
            )))
        }
        unimplemented => Err(eyre!(
            "request method not implemented by language server!: {unimplemented}. Either client should not send request or server should not advertise the capability."
        )),
    }
}

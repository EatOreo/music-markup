use lsp_server::Message;
use lsp_types::{Hover, HoverParams, HoverRequest, LspRequestMethod, Range, Request};
use crate::{common::{state::ServerState, util::{point_to_position, position_to_point}}, language::{standard_library::TypeContext, type_system::types}};
use anyhow::{Result, anyhow};

pub fn handle_request(
    req: &lsp_server::Request,
    state: &mut ServerState,
) -> Result<Message> {
    let method: LspRequestMethod = req.method.clone().into();
    match method {
        HoverRequest::METHOD => {
            let p: HoverParams = serde_json::from_value(req.params.clone())?;
            let doc = &state.docs[&p.text_document_position_params.text_document.uri];
            let point = position_to_point(p.text_document_position_params.position).unwrap();
            let mut node = doc
                .tree
                .root_node()
                .descendant_for_point_range(point, point)
                .unwrap();
            let type_context = TypeContext::default();
            let mut typ = types(node, &doc.body, &type_context);
            while typ.is_err()
                && let Some(p) = node.parent()
                && p.kind() != "source_file"
            {
                node = p;
                typ = types(node, &doc.body, &type_context);
            }
            let response = Hover {
                contents: lsp_types::Contents::MarkedStringList(
                    typ.map(|t| lsp_types::MarkedString::String(t.to_string()))
                        .into_iter()
                        .collect(),
                ),
                range: Some(Range::new(
                    point_to_position(node.start_position())?,
                    point_to_position(node.end_position())?,
                )),
            };
            Ok(Message::Response(lsp_server::Response::new_ok(
                req.id.clone(),
                response,
            )))
        },
        unimplemented => Err(anyhow!(
            "request method not implemented by language server!: {unimplemented}. Either client should not send request or server should not advertise the capability."
        )),
    }
}
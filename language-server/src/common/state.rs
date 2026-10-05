use lsp_types::Uri;
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};
use tree_sitter::{Parser, Tree};

pub struct Doc {
    pub body: String,
    pub tree: Tree,
}
pub struct ServerState {
    pub docs: HashMap<Uri, Doc>,
    pub parser: Parser,
    // the lsp module should not know about the active doc
    // it is the muke document which is currently evaluated by the sound engine and its value is managed by the tui module
    pub active_doc_uri: Option<Uri>,
}

impl ServerState {
    // lsp module should not call this
    pub fn active_doc(&self) -> Option<(&Uri, &Doc)> {
        self.active_doc_uri
            .as_ref()
            .and_then(|u| self.docs.get_key_value(u))
    }
}

pub type SyncState = Arc<RwLock<ServerState>>;

use lsp_types::{Diagnostic, Uri};
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};
use tree_sitter::{Parser, Tree};

pub struct Doc {
    pub body: String,
    pub tree: Tree,
    pub diagnostics: Vec<Diagnostic>,
    // TODO: type?
}
pub struct ServerState {
    pub docs: HashMap<Uri, Doc>,
    pub parser: Parser,
}

impl ServerState {
    pub fn active_doc(&self) -> Option<(&Uri, &Doc)> {
        self.docs.iter().next()
    }
}

pub type SyncState = Arc<RwLock<ServerState>>;

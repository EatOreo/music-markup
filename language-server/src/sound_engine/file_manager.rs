use anyhow::anyhow;
use lsp_types::Uri;
use rodio::{Decoder, Source, source::Buffered};
use std::{
    cell::RefCell,
    collections::HashMap,
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
    rc::Rc,
};

pub type BufferedFile = Buffered<Decoder<BufReader<File>>>;
pub type FileManager = Rc<RefCell<FileManagerCore>>;

pub struct FileManagerCore {
    buffered_file_cache: HashMap<PathBuf, BufferedFile>,
    relative_to_path: Option<PathBuf>,
}
impl FileManagerCore {
    // remember to call update_active_doc!
    pub fn new() -> Self {
        FileManagerCore {
            buffered_file_cache: HashMap::new(),
            relative_to_path: None,
        }
    }
    // called when active document is changed by the sound engine
    pub fn update_active_doc(&mut self, active_doc_path: Option<&Uri>) {
        let relative_to_path = active_doc_path
            .filter(|u| u.scheme() == "file")
            .and_then(|u| u.to_file_path().ok())
            .and_then(|p| p.parent().map(|p| p.to_path_buf()));
        self.relative_to_path = relative_to_path
    }
    pub fn load_source(&mut self, source_path: &str) -> anyhow::Result<BufferedFile> {
        let relative_to = self
            .relative_to_path
            .as_ref()
            .ok_or_else(|| anyhow!("active doc not set in file manager"))?;
        let path = relative_to.join(Path::new(&source_path));

        // TODO: use where server is running as root as backup?
        let src = if let Some(source) = self.buffered_file_cache.get(&path) {
            Buffered::clone(source)
        } else {
            let file = match File::open(&path) {
                Ok(file) => file,
                Err(err) => return Err(anyhow!("{:#?}, {}", path, err)),
            };
            let source = match Decoder::try_from(file) {
                Ok(source) => source.buffered(),
                Err(err) => return Err(anyhow!("{:#?}, {}", path, err)),
            };
            self.buffered_file_cache
                .insert(path.to_owned(), Buffered::clone(&source));
            source
        };
        Ok(src)
    }
    pub fn get_relative_to_path(&self) -> Option<&PathBuf> {
        self.relative_to_path.as_ref()
    }
}
